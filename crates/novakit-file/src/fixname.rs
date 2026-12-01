// SPDX-License-Identifier: Apache-2.0

//! `fixname.rs`（T-M3-09）：修复乱码文件名。
//!
//! 只做**可逆**的那一类：UTF-8 字节被当成 Latin-1 解码出来的 mojibake
//! （`cafÃ©.txt` → `café.txt`、`ä¸­æ–‡` 这类）。反过来的「GBK 字节被当 UTF-8 解」
//! 已经丢失原始字节（`U+FFFD`），无法还原，扫描时直接跳过——宁可漏，不可错改。
//!
//! 纪律：`scan` 只预览，`apply` 必须 `confirmed = true`（R-NOVA-10）。

use novakit_core::fs::safe_fs::SafeFs;
use serde::Serialize;
use std::path::{Path, PathBuf};

use crate::Result;

pub const DEFAULT_MAX_DEPTH: usize = 8;
/// 名字里出现这些字符才值得尝试还原（Latin-1 高位区 + 典型 UTF-8 前导字节）。
const MOJIBAKE_MARKERS: [char; 8] = ['Ã', 'Â', 'â', 'ä', 'å', 'æ', 'ç', 'ð'];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FixCandidate {
    pub dir: String,
    pub current: String,
    pub fixed: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FixReport {
    pub fixed: Vec<FixCandidate>,
    pub skipped: usize,
}

/// 扫目录，返回「能修」的名字清单（不改盘）。
pub fn scan(root: &Path, max_depth: usize) -> Result<Vec<FixCandidate>> {
    if !root.is_dir() {
        return Err(crate::not_found(root.to_string_lossy().into_owned()));
    }
    let mut candidates = Vec::new();
    walk(root, max_depth, 0, &mut candidates);
    candidates.sort_by(|left, right| left.current.cmp(&right.current));
    Ok(candidates)
}

fn walk(dir: &Path, max_depth: usize, depth: usize, out: &mut Vec<FixCandidate>) {
    if depth > max_depth {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_symlink() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if let Some(fixed) = repair(&name)
            && fixed != name
        {
            out.push(FixCandidate {
                dir: dir.to_string_lossy().into_owned(),
                current: name,
                fixed,
            });
        }
        if kind.is_dir() {
            walk(&entry.path(), max_depth, depth + 1, out);
        }
    }
}

/// 把 Latin-1 误解码的名字还原成 UTF-8；不满足条件返回 `None`。
#[must_use]
pub fn repair(name: &str) -> Option<String> {
    if !name
        .chars()
        .any(|character| MOJIBAKE_MARKERS.contains(&character))
    {
        return None;
    }
    let mut bytes = Vec::with_capacity(name.len());
    for character in name.chars() {
        let code = u32::from(character);
        if code > 0xFF {
            return None;
        }
        bytes.push(u8::try_from(code).ok()?);
    }
    let fixed = String::from_utf8(bytes).ok()?;
    if fixed == name || fixed.contains('\u{FFFD}') {
        return None;
    }
    Some(fixed)
}

/// 执行改名；`confirmed` 为假直接 `1001`。任一目标已存在就整体不动。
pub fn apply(fs: &dyn SafeFs, candidates: &[FixCandidate], confirmed: bool) -> Result<FixReport> {
    if !confirmed {
        return Err(crate::invalid_input(
            "fixname 需要显式确认（confirmed = true）".to_string(),
        ));
    }

    let mut plan: Vec<(PathBuf, PathBuf)> = Vec::with_capacity(candidates.len());
    for candidate in candidates {
        let dir = PathBuf::from(&candidate.dir);
        plan.push((dir.join(&candidate.current), dir.join(&candidate.fixed)));
    }
    for (_, target) in &plan {
        if target.exists() {
            return Err(crate::invalid_input(format!(
                "目标已存在，不覆盖：{}",
                target.display()
            )));
        }
    }

    let mut fixed = Vec::with_capacity(plan.len());
    for (from, to) in &plan {
        fs.rename(from, to)?;
    }
    for (candidate, (_, to)) in candidates.iter().zip(plan.iter()) {
        if to.exists() {
            fixed.push(candidate.clone());
        }
    }

    Ok(FixReport { fixed, skipped: 0 })
}

#[cfg(test)]
mod tests {
    use super::*;
    use novakit_core::fs::safe_fs::RealFs;
    use std::fs;

    fn sandbox(name: &str) -> (PathBuf, RealFs) {
        let dir =
            std::env::temp_dir().join(format!("novakit-fixname-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("建临时目录");
        let fs = RealFs::new(dir.clone(), dir.join("tmp"), dir.join("trash"), 1024 * 1024);
        (dir, fs)
    }

    /// `café.txt` 的 UTF-8 字节被当成 Latin-1 解码后的样子。
    const MOJIBAKE: &str = "caf\u{00c3}\u{00a9}.txt";
    const CLEAN: &str = "caf\u{00e9}.txt";

    #[test]
    fn test_repair_restores_utf8_from_latin1() {
        assert_eq!(repair(MOJIBAKE).as_deref(), Some(CLEAN));
        assert_eq!(repair(CLEAN), None, "正常名字不该被判为乱码");
        assert_eq!(repair("plain.txt"), None);
    }

    #[test]
    fn test_scan_finds_mojibake_and_skips_normal_names() {
        let (dir, _fs) = sandbox("scan");
        fs::write(dir.join(MOJIBAKE), b"x").expect("写乱码名");
        fs::write(dir.join("normal.txt"), b"x").expect("写正常名");

        let candidates = scan(&dir, DEFAULT_MAX_DEPTH).expect("能扫");
        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].current, MOJIBAKE);
        assert_eq!(candidates[0].fixed, CLEAN);
    }

    #[test]
    fn test_apply_requires_confirmation() {
        let (dir, fs) = sandbox("confirm");
        fs::write(dir.join(MOJIBAKE), b"x").expect("写");
        let candidates = scan(&dir, DEFAULT_MAX_DEPTH).expect("能扫");
        let err = apply(&fs, &candidates, false).unwrap_err();
        assert_eq!(err.code, 1001);
        assert!(dir.join(MOJIBAKE).exists(), "未确认时不许动盘");
    }

    #[test]
    fn test_apply_renames_to_fixed_name() {
        let (dir, fs) = sandbox("apply");
        fs::write(dir.join(MOJIBAKE), b"x").expect("写");
        let candidates = scan(&dir, DEFAULT_MAX_DEPTH).expect("能扫");
        let report = apply(&fs, &candidates, true).expect("能改");
        assert_eq!(report.fixed.len(), 1);
        assert!(dir.join(CLEAN).exists(), "改名后应存在新名字");
        assert!(!dir.join(MOJIBAKE).exists(), "旧名字应消失");
    }

    #[test]
    fn test_existing_target_blocks_whole_batch() {
        let (dir, fs) = sandbox("collide");
        fs::write(dir.join(MOJIBAKE), b"a").expect("写");
        fs::write(dir.join(CLEAN), b"b").expect("写");
        let candidates = scan(&dir, DEFAULT_MAX_DEPTH).expect("能扫");
        let err = apply(&fs, &candidates, true).unwrap_err();
        assert_eq!(err.code, 1001);
        assert!(err.message.contains("目标已存在"), "{}", err.message);
        assert!(dir.join(MOJIBAKE).exists(), "整体不动");
    }
}
