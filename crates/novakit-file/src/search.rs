// SPDX-License-Identifier: Apache-2.0

//! `search.rs`（T-M3-05 重写）：按文件名（可选按内容）搜索。
//!
//! 相对旧实现的四条修正：
//! 1. **深度上限 64**（旧版无限递归）；
//! 2. **软链一律不跟随**（旧版 `path.is_dir()` 会跟进软链环）；
//! 3. 结果条数上限 + `truncated` 标记（旧版可能返回几十万条）；
//! 4. 目录不存在返回 `1003`，不再被静默吞掉。

use novakit_core::fs::safe_fs::SafeFs;
use serde::Serialize;
use std::path::Path;

use crate::Result;

pub const DEFAULT_MAX_DEPTH: usize = 64;
pub const DEFAULT_MAX_RESULTS: usize = 1000;
/// 内容搜索时单文件读取上限。
pub const CONTENT_BYTES: u64 = 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchOptions {
    /// 文件名子串或通配（`*` 任意串，大小写不敏感）。
    pub query: String,
    pub max_depth: usize,
    pub max_results: usize,
    /// `true` 时同时匹配文件内容（≤ `CONTENT_BYTES`）。
    pub content: bool,
}

impl SearchOptions {
    #[must_use]
    pub fn new(query: impl Into<String>) -> Self {
        Self {
            query: query.into(),
            max_depth: DEFAULT_MAX_DEPTH,
            max_results: DEFAULT_MAX_RESULTS,
            content: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SearchHit {
    pub path: String,
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
    /// 命中来自内容而非文件名。
    pub by_content: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SearchReport {
    pub hits: Vec<SearchHit>,
    pub truncated: bool,
    pub scanned: usize,
}

pub fn search(fs: &dyn SafeFs, root: &Path, options: &SearchOptions) -> Result<SearchReport> {
    if !root.is_dir() {
        return Err(crate::not_found(root.to_string_lossy().into_owned()));
    }
    let mut report = SearchReport {
        hits: Vec::new(),
        truncated: false,
        scanned: 0,
    };
    visit(fs, root, options, 0, &mut report)?;
    Ok(report)
}

fn visit(
    fs: &dyn SafeFs,
    dir: &Path,
    options: &SearchOptions,
    depth: usize,
    report: &mut SearchReport,
) -> Result<()> {
    if depth > options.max_depth || report.truncated {
        return Ok(());
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Ok(());
    };
    for entry in entries.flatten() {
        if report.hits.len() >= options.max_results {
            report.truncated = true;
            return Ok(());
        }
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_symlink() {
            continue;
        }
        let path = entry.path();
        report.scanned = report.scanned.saturating_add(1);
        let name = entry.file_name().to_string_lossy().into_owned();
        let size = entry.metadata().map_or(0, |meta| meta.len());

        if kind.is_dir() {
            if glob_like(&name, &options.query) {
                report.hits.push(hit(&path, &name, true, size, false));
            }
            visit(fs, &path, options, depth + 1, report)?;
        } else if kind.is_file() && glob_like(&name, &options.query) {
            report.hits.push(hit(&path, &name, false, size, false));
        } else if kind.is_file() && options.content && content_matches(fs, &path, &options.query) {
            report.hits.push(hit(&path, &name, false, size, true));
        }
    }
    Ok(())
}

fn hit(path: &Path, name: &str, is_dir: bool, size: u64, by_content: bool) -> SearchHit {
    SearchHit {
        path: path.to_string_lossy().into_owned(),
        name: name.to_string(),
        is_dir,
        size,
        by_content,
    }
}

fn content_matches(fs: &dyn SafeFs, path: &Path, query: &str) -> bool {
    let Ok(bytes) = fs.read_bytes(path, CONTENT_BYTES) else {
        return false;
    };
    let Ok(text) = String::from_utf8(bytes) else {
        return false;
    };
    text.to_lowercase().contains(&query.to_lowercase())
}

/// 子串或 `*` 通配，大小写不敏感。`*` 号段必须按序出现，非首段贴头、非末段贴尾。
#[must_use]
pub fn glob_like(name: &str, pattern: &str) -> bool {
    let name = name.to_lowercase();
    let pattern = pattern.to_lowercase();
    if pattern.is_empty() {
        return false;
    }
    if !pattern.contains('*') {
        return name.contains(&pattern);
    }
    let mut rest = name.as_str();
    for (index, part) in pattern.split('*').enumerate() {
        if part.is_empty() {
            continue;
        }
        let Some(found) = rest.find(part) else {
            return false;
        };
        if index == 0 && !pattern.starts_with('*') && found != 0 {
            return false;
        }
        rest = &rest[found + part.len()..];
    }
    if pattern.ends_with('*') {
        return true;
    }
    pattern
        .rsplit('*')
        .next()
        .is_some_and(|tail| name.ends_with(tail))
}

#[cfg(test)]
mod tests {
    use super::*;
    use novakit_core::fs::safe_fs::RealFs;
    use std::fs;

    fn sandbox(name: &str) -> (std::path::PathBuf, RealFs) {
        let dir =
            std::env::temp_dir().join(format!("novakit-search-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("建临时目录");
        let fs = RealFs::new(
            dir.clone(),
            dir.join("tmp"),
            dir.join("trash"),
            4 * 1024 * 1024,
        );
        (dir, fs)
    }

    #[test]
    fn test_name_substring_is_case_insensitive() {
        let (dir, fs) = sandbox("substr");
        fs::write(dir.join("Report.TXT"), b"x").expect("写");
        fs::write(dir.join("other.md"), b"x").expect("写");

        let report = search(&fs, &dir, &SearchOptions::new("report")).expect("能搜");
        assert_eq!(report.hits.len(), 1);
        assert_eq!(report.hits[0].name, "Report.TXT");
        assert!(!report.hits[0].by_content);
    }

    #[test]
    fn test_glob_pattern_matches_extension() {
        assert!(glob_like("a.txt", "*.txt"));
        assert!(glob_like("b.TXT", "*.txt"));
        assert!(!glob_like("a.txt", "*.md"));
        assert!(glob_like("report-2026-final.txt", "report*final*"));
        assert!(!glob_like("xreport-2026.txt", "report*"));
    }

    #[test]
    fn test_symlink_loop_does_not_recurse_forever() {
        let (dir, fs) = sandbox("loop");
        fs::write(dir.join("a.txt"), b"x").expect("写");
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&dir, dir.join("self")).expect("建软链环");
        }
        let report = search(&fs, &dir, &SearchOptions::new("*")).expect("能搜");
        assert_eq!(report.scanned, 1, "只有 a.txt 参与匹配，软链 self 不计入");
        assert!(report.hits.iter().all(|hit| hit.name != "self"));
    }

    #[test]
    fn test_depth_limit_applies() {
        let (dir, fs) = sandbox("depth");
        let deep = dir.join("a").join("b");
        fs::create_dir_all(&deep).expect("建目录");
        fs::write(deep.join("needle.txt"), b"x").expect("写");

        let mut options = SearchOptions::new("needle");
        options.max_depth = 0;
        assert!(search(&fs, &dir, &options).expect("能搜").hits.is_empty());

        options.max_depth = 4;
        assert_eq!(search(&fs, &dir, &options).expect("能搜").hits.len(), 1);
    }

    #[test]
    fn test_result_cap_sets_truncated() {
        let (dir, fs) = sandbox("cap");
        for index in 0..5 {
            fs::write(dir.join(format!("hit-{index}.txt")), b"x").expect("写");
        }
        let mut options = SearchOptions::new("hit");
        options.max_results = 3;
        let report = search(&fs, &dir, &options).expect("能搜");
        assert_eq!(report.hits.len(), 3);
        assert!(report.truncated);
    }

    #[test]
    fn test_content_search_finds_text_inside_file() {
        let (dir, fs) = sandbox("content");
        fs::write(dir.join("notes.md"), "这里写着 NovaKit 的约定").expect("写");
        let mut options = SearchOptions::new("novakit");
        options.content = true;
        let report = search(&fs, &dir, &options).expect("能搜");
        assert_eq!(report.hits.len(), 1);
        assert!(report.hits[0].by_content);
    }

    #[test]
    fn test_missing_root_is_1003() {
        let (dir, fs) = sandbox("missing");
        let err = search(&fs, &dir.join("nope"), &SearchOptions::new("x")).unwrap_err();
        assert_eq!(err.code, 1003);
    }
}
