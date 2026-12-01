// SPDX-License-Identifier: Apache-2.0

//! `rename.rs`（T-M3-01）：批量重命名——先算全量映射，再全检冲突，最后逐条执行。
//!
//! 三条硬约束：
//! 1. 预览与执行**共用同一张映射表**：`plan()` 只算一次，`execute()` 不重算；
//! 2. 目标已存在 → `1001`，绝不覆盖；
//! 3. 任一条执行失败 → 回滚已完成条目（逐条反向 `SafeFs::rename`），失败原因原样上报。

use novakit_core::fs::safe_fs::SafeFs;
use regex::Regex;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::Result;

/// 模板规则。占位符：`{n}` 序号、`{n:03}` 补零序号、`{name}` 原名（不含扩展名）、
/// `{ext}` 扩展名（不含点）、`{date}` UTC `YYYY-MM-DD`、`{time}` UTC `HHMMSS`。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Template {
    pub pattern: String,
    pub start: u64,
    pub step: u64,
}

/// 正则规则：`$1` 引用捕获组，作用于**完整文件名**（含扩展名）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegexRule {
    pub pattern: String,
    pub replacement: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rule {
    Template(Template),
    Regex(RegexRule),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RenameItem {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RenamePlan {
    pub items: Vec<RenameItem>,
    pub conflicts: Vec<String>,
}

impl RenamePlan {
    #[must_use]
    pub fn is_clean(&self) -> bool {
        self.conflicts.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RenameReport {
    pub renamed: Vec<RenameItem>,
    pub rolled_back: Vec<RenameItem>,
}

/// 算出全量映射；不碰磁盘，冲突只含组内重复与非法名。
pub fn plan(paths: &[PathBuf], rule: &Rule) -> Result<RenamePlan> {
    let today = today_utc();
    let mut items = Vec::with_capacity(paths.len());
    let mut conflicts = Vec::new();

    for (index, path) in paths.iter().enumerate() {
        let name = new_name(rule, index, path, today)?;
        if let Some(reason) = name_problem(&name) {
            conflicts.push(format!("{}：{reason}", path.display()));
        }
        let target = path.with_file_name(&name);
        let item = RenameItem {
            from: path.to_string_lossy().into_owned(),
            to: target.to_string_lossy().into_owned(),
        };
        if items.iter().any(|other: &RenameItem| other.to == item.to) {
            conflicts.push(format!("目标名重复：{}", item.to));
        }
        if item.to == item.from {
            conflicts.push(format!("新名与原名相同：{}", item.to));
        }
        items.push(item);
    }

    Ok(RenamePlan { items, conflicts })
}

/// 执行映射表：先全检目标存在，再逐条改；失败则回滚并上报。
pub fn execute(fs: &dyn SafeFs, plan: &RenamePlan, confirmed: bool) -> Result<RenameReport> {
    if !plan.is_clean() {
        return Err(crate::invalid_input(format!(
            "映射有冲突，拒绝执行：{}",
            plan.conflicts.join("；")
        )));
    }
    if !confirmed {
        return Err(crate::invalid_input(
            "重命名会改文件系统，需要显式确认（confirmed = true）".to_string(),
        ));
    }
    reject_existing_targets(fs, &plan.items)?;

    let mut done: Vec<RenameItem> = Vec::new();
    for item in &plan.items {
        if let Err(err) = fs.rename(Path::new(&item.from), Path::new(&item.to)) {
            let rolled_back = rollback(fs, &done);
            return Err(crate::invalid_input(format!(
                "第 {} 条失败（{}）：{err}；已回滚 {} 条",
                done.len() + 1,
                item.from,
                rolled_back.len()
            )));
        }
        done.push(item.clone());
    }

    Ok(RenameReport {
        renamed: done,
        rolled_back: Vec::new(),
    })
}

fn reject_existing_targets(fs: &dyn SafeFs, items: &[RenameItem]) -> Result<()> {
    for item in items {
        if fs.exists(Path::new(&item.to))? {
            return Err(crate::invalid_input(format!(
                "目标已存在，不覆盖：{}",
                item.to
            )));
        }
    }
    Ok(())
}

fn rollback(fs: &dyn SafeFs, done: &[RenameItem]) -> Vec<RenameItem> {
    let mut rolled = Vec::new();
    for item in done.iter().rev() {
        if fs
            .rename(Path::new(&item.to), Path::new(&item.from))
            .is_ok()
        {
            rolled.push(item.clone());
        }
    }
    rolled
}

fn new_name(rule: &Rule, index: usize, path: &Path, today: (i64, u32, u32)) -> Result<String> {
    let file_name = path
        .file_name()
        .ok_or_else(|| crate::invalid_input(format!("没有文件名：{}", path.display())))?
        .to_string_lossy()
        .into_owned();

    match rule {
        Rule::Regex(rule) => {
            let regex = Regex::new(&rule.pattern)
                .map_err(|e| crate::invalid_input(format!("正则不合法：{e}")))?;
            Ok(regex
                .replace_all(&file_name, rule.replacement.as_str())
                .into_owned())
        }
        Rule::Template(template) => {
            let ordinal = template.start.saturating_add(
                u64::try_from(index)
                    .unwrap_or(0)
                    .saturating_mul(template.step),
            );
            expand(&template.pattern, ordinal, path, today)
        }
    }
}

/// 展开 `{n}` 系占位符；`{n:03}` 用 3 位补零。
fn expand(pattern: &str, ordinal: u64, path: &Path, today: (i64, u32, u32)) -> Result<String> {
    let stem = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default();
    let ext = path
        .extension()
        .map(|ext| ext.to_string_lossy().into_owned())
        .unwrap_or_default();

    let mut out = String::new();
    let mut rest = pattern;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let Some(end) = after.find('}') else {
            out.push_str(&rest[start..]);
            return Ok(out);
        };
        let key = &after[..end];
        out.push_str(&placeholder(key, ordinal, &stem, &ext, today)?);
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

fn placeholder(
    key: &str,
    ordinal: u64,
    stem: &str,
    ext: &str,
    today: (i64, u32, u32),
) -> Result<String> {
    let (name, width) = match key.split_once(':') {
        Some((name, digits)) => {
            let width = digits
                .parse::<usize>()
                .map_err(|_| crate::invalid_input(format!("宽度不合法：{{{key}}}")))?;
            (name, Some(width))
        }
        None => (key, None),
    };

    let (year, month, day) = today;
    Ok(match name {
        "n" => {
            let text = ordinal.to_string();
            match width {
                Some(width) if text.len() < width => {
                    format!("{}{text}", "0".repeat(width - text.len()))
                }
                _ => text,
            }
        }
        "name" => stem.to_string(),
        "ext" => ext.to_string(),
        "date" => format!("{year:04}-{month:02}-{day:02}"),
        other => return Err(crate::invalid_input(format!("未知占位符：{{{other}}}"))),
    })
}

fn name_problem(name: &str) -> Option<String> {
    if name.is_empty() {
        return Some("新名为空".to_string());
    }
    if name == "." || name == ".." {
        return Some("新名不能是 . 或 ..".to_string());
    }
    if name.contains('/') || name.contains('\\') || name.contains('\0') {
        return Some("新名不能含分隔符或 NUL".to_string());
    }
    None
}

/// 当前 UTC 的年月日（不引 chrono）。
fn today_utc() -> (i64, u32, u32) {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |delta| delta.as_secs());
    civil_from_days(i64::try_from(secs / 86_400).unwrap_or(0))
}

/// Howard Hinnant 的 `civil_from_days`：1970-01-01 起的天数 → (年, 月, 日)。
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = u32::try_from(doy - (153 * mp + 2) / 5 + 1).unwrap_or(1);
    let month = u32::try_from(if mp < 10 { mp + 3 } else { mp - 9 }).unwrap_or(1);
    (if month <= 2 { year + 1 } else { year }, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;
    use novakit_core::fs::safe_fs::RealFs;
    use std::fs;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn sandbox(name: &str, files: &[&str]) -> (PathBuf, RealFs) {
        let dir =
            std::env::temp_dir().join(format!("novakit-rename-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("建临时目录");
        for file in files {
            fs::write(dir.join(file), b"x").expect("写夹具");
        }
        let fs = RealFs::new(dir.clone(), dir.join("tmp"), dir.join("trash"), 1024 * 1024);
        (dir, fs)
    }

    fn paths(dir: &Path, names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(|name| dir.join(name)).collect()
    }

    fn template(pattern: &str) -> Rule {
        Rule::Template(Template {
            pattern: pattern.to_string(),
            start: 1,
            step: 1,
        })
    }

    #[test]
    fn test_template_sequence_renames_all() {
        let (dir, fs) = sandbox("seq", &["a.txt", "b.txt", "c.txt"]);
        let plan = plan(
            &paths(&dir, &["a.txt", "b.txt", "c.txt"]),
            &template("{n:02}_{name}.{ext}"),
        )
        .expect("能算映射");
        assert!(plan.is_clean(), "{:?}", plan.conflicts);
        assert_eq!(plan.items.len(), 3);

        let report = execute(&fs, &plan, true).expect("能执行");
        assert_eq!(report.renamed.len(), 3);
        assert!(report.rolled_back.is_empty());
        for name in ["01_a.txt", "02_b.txt", "03_c.txt"] {
            assert!(dir.join(name).exists(), "{name} 应存在");
        }
    }

    #[test]
    fn test_target_exists_is_1001_and_nothing_moves() {
        let (dir, fs) = sandbox("exists", &["a.txt", "01_a.txt"]);
        let plan =
            plan(&paths(&dir, &["a.txt"]), &template("{n:02}_{name}.{ext}")).expect("能算映射");
        let err = execute(&fs, &plan, true).unwrap_err();
        assert_eq!(err.code, 1001);
        assert!(err.message.contains("目标已存在"), "{}", err.message);
        assert!(dir.join("a.txt").exists(), "原件不能被改");
    }

    #[test]
    fn test_duplicate_target_is_conflict() {
        let (dir, _fs) = sandbox("dup", &["a.txt", "b.txt"]);
        let plan =
            plan(&paths(&dir, &["a.txt", "b.txt"]), &template("same.txt")).expect("能算映射");
        assert!(!plan.is_clean());
        assert!(
            plan.conflicts
                .iter()
                .any(|conflict| conflict.contains("目标名重复")),
            "{:?}",
            plan.conflicts
        );
    }

    #[test]
    fn test_same_name_is_conflict() {
        let (dir, _fs) = sandbox("same", &["a.txt"]);
        let plan = plan(&paths(&dir, &["a.txt"]), &template("{name}.{ext}")).expect("能算映射");
        assert!(
            plan.conflicts
                .iter()
                .any(|conflict| conflict.contains("新名与原名相同")),
            "{:?}",
            plan.conflicts
        );
    }

    #[test]
    fn test_unconfirmed_is_1001() {
        let (dir, fs) = sandbox("unconfirmed", &["a.txt"]);
        let plan = plan(&paths(&dir, &["a.txt"]), &template("b.txt")).expect("能算映射");
        let err = execute(&fs, &plan, false).unwrap_err();
        assert_eq!(err.code, 1001);
        assert!(err.message.contains("确认"), "{}", err.message);
        assert!(dir.join("a.txt").exists());
    }

    #[test]
    fn test_regex_rule_uses_capture_group() {
        let (dir, fs) = sandbox("regex", &["IMG_1234.jpg"]);
        let rule = Rule::Regex(RegexRule {
            pattern: r"^IMG_(\d+)".to_string(),
            replacement: "Photo_$1".to_string(),
        });
        let plan = plan(&paths(&dir, &["IMG_1234.jpg"]), &rule).expect("能算映射");
        assert_eq!(
            plan.items[0].to,
            dir.join("Photo_1234.jpg").to_string_lossy()
        );
        execute(&fs, &plan, true).expect("能执行");
        assert!(dir.join("Photo_1234.jpg").exists());
    }

    #[test]
    fn test_unknown_placeholder_is_1001() {
        let (dir, _fs) = sandbox("placeholder", &["a.txt"]);
        let err = plan(&paths(&dir, &["a.txt"]), &template("{nope}.txt")).unwrap_err();
        assert_eq!(err.code, 1001);
        assert!(err.message.contains("未知占位符"), "{}", err.message);
    }

    #[test]
    fn test_date_placeholder_shape() {
        let (dir, _fs) = sandbox("date", &["a.txt"]);
        let plan =
            plan(&paths(&dir, &["a.txt"]), &template("{date}-{name}.{ext}")).expect("能算映射");
        let name = Path::new(&plan.items[0].to)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let (date_part, rest) = name.split_at(10);
        assert!(date_part.starts_with("20"), "{name}");
        assert_eq!(&date_part[4..5], "-");
        assert_eq!(&date_part[7..8], "-");
        assert_eq!(rest, "-a.txt");
    }

    /// 第 2 条 rename 报错的假 SafeFs：验证「失败即回滚」。
    struct FailingFs {
        inner: RealFs,
        calls: AtomicUsize,
    }

    impl SafeFs for FailingFs {
        fn read_bytes(&self, path: &Path, max_bytes: u64) -> Result<Vec<u8>> {
            self.inner.read_bytes(path, max_bytes)
        }
        fn write_atomic(&self, path: &Path, bytes: &[u8]) -> Result<()> {
            self.inner.write_atomic(path, bytes)
        }
        fn rename(&self, from: &Path, to: &Path) -> Result<()> {
            let calls = self.calls.fetch_add(1, Ordering::SeqCst);
            if calls == 1 {
                return Err(novakit_core::error::NkError::new(4001)
                    .with_message("模拟第 2 条失败".to_string()));
            }
            self.inner.rename(from, to)
        }
        fn exists(&self, path: &Path) -> Result<bool> {
            self.inner.exists(path)
        }
        fn concat(&self, sources: &[PathBuf], target: &Path) -> Result<u64> {
            self.inner.concat(sources, target)
        }
        fn read_prefix(&self, path: &Path, max_bytes: usize) -> Result<Vec<u8>> {
            self.inner.read_prefix(path, max_bytes)
        }
        fn read_stream(
            &self,
            path: &Path,
            chunk: usize,
            sink: &mut dyn FnMut(&[u8]) -> Result<()>,
        ) -> Result<u64> {
            self.inner.read_stream(path, chunk, sink)
        }
        fn ensure_temp_dir(&self, prefix: &str) -> Result<PathBuf> {
            self.inner.ensure_temp_dir(prefix)
        }
        fn move_to_trash(&self, path: &Path) -> Result<()> {
            self.inner.move_to_trash(path)
        }
    }

    #[test]
    fn test_failure_rolls_back_done_items() {
        let (dir, real) = sandbox("rollback", &["a.txt", "b.txt"]);
        let fs = FailingFs {
            inner: real,
            calls: AtomicUsize::new(0),
        };
        let plan =
            plan(&paths(&dir, &["a.txt", "b.txt"]), &template("{n:02}.txt")).expect("能算映射");
        let err = execute(&fs, &plan, true).unwrap_err();
        assert_eq!(err.code, 1001);
        assert!(err.message.contains("已回滚 1 条"), "{}", err.message);
        assert!(dir.join("a.txt").exists(), "第 1 条必须被回滚");
        assert!(!dir.join("01.txt").exists(), "不能留下半成品");
    }
}
