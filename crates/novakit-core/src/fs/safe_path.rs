// SPDX-License-Identifier: Apache-2.0

//! 路径闸门（手册 18.4 七步链）。所有读写盘的第一道门。
//!
//! 七步顺序不能换：后面的步骤依赖前面的结论。
//! 1. 形态（非空 / ≤1024 字节 / 无 NUL 与控制字符）→ 1001
//! 2. 展开（`~`、绝对路径）后必须落在授权根内 → 1002
//! 3. 词法归一并折叠 `.` 与 `..`（不碰磁盘）→ 1002
//! 4. 根前缀按**路径组件**比较（`/a/bc` 不算在 `/a/b` 内）→ 1002
//! 5. 真实化已存在的最深祖先，重做第 4 步 → 1002
//! 6. 存在性：读必须存在；写允许目标不存在，但父目录必须存在且是目录 → 1003
//! 7. 容量与权限：父目录可写位 → 2001（磁盘余量交给真实写入失败的 4001）
//!
//! 性能纪律（手册 2197）：目录遍历类工具只对根走完整七步，条目路径由「已解析父目录 + 单段名字」拼出，
//! 单段名字用 [`check_segment`] 校验，绝不逐条 `canonicalize`。

use crate::error::NkError;
use std::path::{Component, Path, PathBuf};

/// 读写分叉。第 5 步 canonicalize 的对象不同，是这条链最容易写错的地方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Read,
    Write,
}

/// 七步的完整形态。附录 D 的 `SafePath::resolve` 是它的薄包装。
pub fn resolve_checked(root: &Path, user: &str, mode: Mode) -> Result<PathBuf, NkError> {
    let raw = check_shape(user)?;
    let expanded = expand_home(raw)?;
    let candidate = if expanded.is_absolute() {
        expanded
    } else {
        root.join(expanded)
    };
    let lexical = normalize_lexical(&candidate)?;

    let root_lexical = normalize_lexical(root)?;
    if !is_inside(&root_lexical, &lexical) {
        return Err(escape(&lexical, root));
    }

    let anchor = deepest_existing_ancestor(&lexical);
    let real_anchor = anchor.canonicalize().map_err(|_| escape(&anchor, root))?;
    let root_real = root.canonicalize().map_err(|_| {
        NkError::new(1002).with_message(format!("授权根不是一个存在的目录：{}", root.display()))
    })?;
    if !is_inside(&root_real, &real_anchor) {
        return Err(
            NkError::new(1002).with_message("该位置经符号链接指向授权根之外，已拒绝".to_string())
        );
    }

    match mode {
        Mode::Read => require_exists(&lexical)?,
        Mode::Write => require_parent_dir(&lexical)?,
    }
    check_capacity(&lexical, mode)?;
    Ok(lexical)
}

/// 附录 D 基线：`SafePath::resolve` 走只读模式（最严格）。写操作必须显式用 [`resolve_checked`] + [`Mode::Write`]。
pub struct SafePath;

impl SafePath {
    pub fn resolve(root: &Path, user_path: &str) -> Result<PathBuf, NkError> {
        resolve_checked(root, user_path, Mode::Read)
    }

    /// 组件级前缀判定：`/a/bc` 不算在 `/a/b` 内。
    #[must_use]
    pub fn is_inside(root: &Path, resolved: &Path) -> bool {
        is_inside(root, resolved)
    }
}

/// 组件级前缀判定。内部先做一次词法归一：传进来未归一的路径（含 `.`/`..`）也不会给出错的安全结论。
#[must_use]
pub fn is_inside(root: &Path, resolved: &Path) -> bool {
    let (Ok(root), Ok(resolved)) = (normalize_lexical(root), normalize_lexical(resolved)) else {
        return false;
    };
    let mut target = resolved.components();
    for expected in root.components() {
        match target.next() {
            Some(actual) if actual == expected => {}
            _ => return false,
        }
    }
    true
}

/// 单段名字校验（手册 2197）：拒绝 `/`、`\`、`..`、NUL、长度 >255。
pub fn check_segment(segment: &str) -> Result<(), NkError> {
    if segment.is_empty() {
        return Err(NkError::new(1001).with_message("名字为空".to_string()));
    }
    if segment.len() > 255 {
        return Err(NkError::new(1001).with_message("名字超过 255 字节".to_string()));
    }
    if segment == "." || segment == ".." {
        return Err(NkError::new(1002).with_message("名字不能是 . 或 ..".to_string()));
    }
    if segment.contains('/') || segment.contains('\\') || segment.contains('\0') {
        return Err(NkError::new(1002).with_message("名字不能包含路径分隔符或 NUL".to_string()));
    }
    Ok(())
}

// ── 七步的零件 ──────────────────────────────────────────────────────

fn check_shape(user: &str) -> Result<&str, NkError> {
    if user.is_empty() {
        return Err(NkError::new(1001).with_message("路径为空".to_string()));
    }
    if user.len() > 1024 {
        return Err(NkError::new(1001).with_message("路径超过 1024 字节".to_string()));
    }
    if user.chars().any(char::is_control) {
        return Err(NkError::new(1001).with_message("路径含控制字符".to_string()));
    }
    Ok(user)
}

fn expand_home(raw: &str) -> Result<PathBuf, NkError> {
    if raw == "~" || raw.starts_with("~/") {
        let home = std::env::var_os("HOME")
            .ok_or_else(|| NkError::new(1002).with_message("无法确定家目录".to_string()))?;
        let rest = raw.strip_prefix("~/").unwrap_or("");
        return Ok(PathBuf::from(home).join(rest));
    }
    Ok(PathBuf::from(raw))
}

fn normalize_lexical(path: &Path) -> Result<PathBuf, NkError> {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Prefix(prefix) => out.push(prefix.as_os_str()),
            Component::RootDir => out.push(Path::new(std::path::MAIN_SEPARATOR_STR)),
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    return Err(
                        NkError::new(1002).with_message("路径用 .. 越过了文件系统根".to_string())
                    );
                }
            }
            Component::Normal(segment) => out.push(segment),
        }
    }
    if out.as_os_str().is_empty() {
        return Err(NkError::new(1002).with_message("路径归一后为空".to_string()));
    }
    Ok(out)
}

fn deepest_existing_ancestor(path: &Path) -> PathBuf {
    let mut current = path.to_path_buf();
    loop {
        if current.exists() {
            return current;
        }
        match current.parent() {
            Some(parent) if parent != current => current = parent.to_path_buf(),
            _ => return current,
        }
    }
}

fn require_exists(path: &Path) -> Result<(), NkError> {
    if path.exists() {
        return Ok(());
    }
    Err(NkError::new(1003).with_message(format!("文件已不存在：{}", path.display())))
}

fn require_parent_dir(path: &Path) -> Result<(), NkError> {
    let parent = path
        .parent()
        .ok_or_else(|| NkError::new(1001).with_message("写入目标没有父目录".to_string()))?;
    if !parent.is_dir() {
        return Err(
            NkError::new(1003).with_message(format!("目标目录不存在：{}", parent.display()))
        );
    }
    Ok(())
}

fn check_capacity(path: &Path, mode: Mode) -> Result<(), NkError> {
    if mode == Mode::Read {
        return Ok(());
    }
    let parent = path
        .parent()
        .ok_or_else(|| NkError::new(1001).with_message("写入目标没有父目录".to_string()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let meta = std::fs::metadata(parent)
            .map_err(|e| NkError::new(1003).with_message(format!("目标目录不可读：{e}")))?;
        if meta.permissions().mode() & 0o200 == 0 {
            return Err(
                NkError::new(2001).with_message(format!("没有写入权限：{}", parent.display()))
            );
        }
    }
    #[cfg(not(unix))]
    let _ = parent;
    Ok(())
}

fn escape(path: &Path, root: &Path) -> NkError {
    NkError::new(1002).with_message(format!(
        "这个路径不在允许范围内：{} 不在 {} 内",
        path.display(),
        root.display()
    ))
}
