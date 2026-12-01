// SPDX-License-Identifier: Apache-2.0

//! `diff.rs`（T-M3-08）：unified diff。
//!
//! 故意不引 `similar`/`diff` crate（新增依赖要走审批）：用 LCS 动态规划手写，
//! 行数上限 `MAX_LINES`，超过直接 `1001`——比 O(n·m) 内存炸掉好。

use novakit_core::fs::safe_fs::SafeFs;
use serde::Serialize;
use std::path::Path;

use crate::Result;

/// 参与比较的单侧最大行数（DP 表是 n×m 个 u32，2000 行≈16 MiB）。
pub const MAX_LINES: usize = 2000;
pub const DEFAULT_CONTEXT: usize = 3;
/// diff 读取的单文件上限。
pub const DIFF_BYTES: u64 = 4 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Op {
    Keep,
    Add,
    Remove,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DiffLine {
    /// `"+"` 新增、`"-"` 删除、`" "` 上下文。
    pub kind: &'static str,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DiffHunk {
    pub header: String,
    pub old_start: usize,
    pub old_lines: usize,
    pub new_start: usize,
    pub new_lines: usize,
    pub lines: Vec<DiffLine>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DiffReport {
    pub same: bool,
    pub added: usize,
    pub removed: usize,
    pub hunks: Vec<DiffHunk>,
    /// 标准 unified 文本，可直接给 UI 渲染。
    pub unified: String,
}

/// 比较两段文本。
pub fn diff_text(old: &str, new: &str, context: usize) -> Result<DiffReport> {
    let old_lines = split_lines(old);
    let new_lines = split_lines(new);
    if old_lines.len() > MAX_LINES || new_lines.len() > MAX_LINES {
        return Err(crate::invalid_input(format!(
            "行数超过上限 {MAX_LINES}（旧 {} 行 / 新 {} 行），请先分卷比较",
            old_lines.len(),
            new_lines.len()
        )));
    }
    if old_lines == new_lines {
        return Ok(DiffReport {
            same: true,
            added: 0,
            removed: 0,
            hunks: Vec::new(),
            unified: String::new(),
        });
    }

    let script = edits(&old_lines, &new_lines);
    let added = script.iter().filter(|(op, ..)| *op == Op::Add).count();
    let removed = script.iter().filter(|(op, ..)| *op == Op::Remove).count();
    let hunks = build_hunks(&script, &old_lines, &new_lines, context.max(1));
    let unified = render_unified(&hunks);

    Ok(DiffReport {
        same: false,
        added,
        removed,
        hunks,
        unified,
    })
}

/// 比较两个文件（内容走 SafeFs）。
pub fn diff_files(fs: &dyn SafeFs, old: &Path, new: &Path) -> Result<DiffReport> {
    let old_text = read_text(fs, old)?;
    let new_text = read_text(fs, new)?;
    diff_text(&old_text, &new_text, DEFAULT_CONTEXT)
}

fn read_text(fs: &dyn SafeFs, path: &Path) -> Result<String> {
    let bytes = fs.read_bytes(path, DIFF_BYTES)?;
    String::from_utf8(bytes).map_err(|error| {
        crate::invalid_input(format!(
            "{} 不是 UTF-8 文本（第 {} 字节起非法）",
            path.display(),
            error.utf8_error().valid_up_to()
        ))
    })
}

fn split_lines(text: &str) -> Vec<&str> {
    if text.is_empty() {
        return Vec::new();
    }
    text.lines().collect()
}

/// LCS 编辑脚本：返回 `(op, 旧行号, 新行号)`，行号 0 基。
fn edits(old: &[&str], new: &[&str]) -> Vec<(Op, usize, usize)> {
    let rows = old.len();
    let cols = new.len();
    let mut table = vec![0u32; (rows + 1) * (cols + 1)];
    for row in (0..rows).rev() {
        for col in (0..cols).rev() {
            let value = if old[row] == new[col] {
                table[(row + 1) * (cols + 1) + col + 1] + 1
            } else {
                table[(row + 1) * (cols + 1) + col].max(table[row * (cols + 1) + col + 1])
            };
            table[row * (cols + 1) + col] = value;
        }
    }

    let mut script = Vec::new();
    let (mut row, mut col) = (0usize, 0usize);
    while row < rows && col < cols {
        if old[row] == new[col] {
            script.push((Op::Keep, row, col));
            row += 1;
            col += 1;
        } else if table[(row + 1) * (cols + 1) + col] >= table[row * (cols + 1) + col + 1] {
            script.push((Op::Remove, row, col));
            row += 1;
        } else {
            script.push((Op::Add, row, col));
            col += 1;
        }
    }
    while row < rows {
        script.push((Op::Remove, row, col));
        row += 1;
    }
    while col < cols {
        script.push((Op::Add, row, col));
        col += 1;
    }
    script
}

fn build_hunks(
    script: &[(Op, usize, usize)],
    old: &[&str],
    new: &[&str],
    context: usize,
) -> Vec<DiffHunk> {
    let changed: Vec<usize> = script
        .iter()
        .enumerate()
        .filter(|(_, (op, ..))| *op != Op::Keep)
        .map(|(index, _)| index)
        .collect();
    if changed.is_empty() {
        return Vec::new();
    }

    let mut groups: Vec<(usize, usize)> = Vec::new();
    let mut start = changed[0].saturating_sub(context);
    let mut end = (changed[0] + context).min(script.len() - 1);
    for index in &changed[1..] {
        let lower = index.saturating_sub(context);
        if lower <= end + 1 {
            end = (index + context).min(script.len() - 1);
        } else {
            groups.push((start, end));
            start = lower;
            end = (index + context).min(script.len() - 1);
        }
    }
    groups.push((start, end));

    groups
        .into_iter()
        .filter_map(|(from, to)| hunk_of(&script[from..=to], old, new))
        .collect()
}

fn hunk_of(slice: &[(Op, usize, usize)], old: &[&str], new: &[&str]) -> Option<DiffHunk> {
    let first = slice.first()?;
    let last = slice.last()?;
    let old_start = first.1 + 1;
    let new_start = first.2 + 1;
    let old_lines = last.1 + 1 - first.1;
    let new_lines = last.2 + 1 - first.2;

    let lines: Vec<DiffLine> = slice
        .iter()
        .map(|(op, old_index, new_index)| match op {
            Op::Keep => DiffLine {
                kind: " ",
                text: old.get(*old_index).copied().unwrap_or_default().to_string(),
            },
            Op::Remove => DiffLine {
                kind: "-",
                text: old.get(*old_index).copied().unwrap_or_default().to_string(),
            },
            Op::Add => DiffLine {
                kind: "+",
                text: new.get(*new_index).copied().unwrap_or_default().to_string(),
            },
        })
        .collect();

    Some(DiffHunk {
        header: format!("@@ -{old_start},{old_lines} +{new_start},{new_lines} @@"),
        old_start,
        old_lines,
        new_start,
        new_lines,
        lines,
    })
}

fn render_unified(hunks: &[DiffHunk]) -> String {
    let mut out = String::new();
    for hunk in hunks {
        out.push_str(&hunk.header);
        out.push('\n');
        for line in &hunk.lines {
            out.push_str(line.kind);
            out.push_str(&line.text);
            out.push('\n');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use novakit_core::fs::safe_fs::RealFs;
    use std::fs;

    fn sandbox(name: &str) -> (std::path::PathBuf, RealFs) {
        let dir = std::env::temp_dir().join(format!("novakit-diff-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("建临时目录");
        let fs = RealFs::new(
            dir.clone(),
            dir.join("tmp"),
            dir.join("trash"),
            8 * 1024 * 1024,
        );
        (dir, fs)
    }

    #[test]
    fn test_identical_text_has_no_hunks() {
        let report = diff_text("a\nb\n", "a\nb\n", 3).expect("能比较");
        assert!(report.same);
        assert!(report.hunks.is_empty());
        assert_eq!(report.unified, "");
        assert_eq!(report.added, 0);
        assert_eq!(report.removed, 0);
    }

    #[test]
    fn test_single_line_change() {
        let report = diff_text("a\nb\nc\n", "a\nB\nc\n", 3).expect("能比较");
        assert!(!report.same);
        assert_eq!(report.added, 1);
        assert_eq!(report.removed, 1);
        assert_eq!(report.hunks.len(), 1);
        assert_eq!(report.hunks[0].header, "@@ -1,3 +1,3 @@");
        let kinds: Vec<&str> = report.hunks[0].lines.iter().map(|line| line.kind).collect();
        assert_eq!(kinds, vec![" ", "-", "+", " "]);
        assert!(report.unified.contains("-b\n"));
        assert!(report.unified.contains("+B\n"));
    }

    #[test]
    fn test_pure_append_is_one_hunk() {
        let report = diff_text("a\n", "a\nb\nc\n", 3).expect("能比较");
        assert_eq!(report.added, 2);
        assert_eq!(report.removed, 0);
        assert_eq!(report.hunks.len(), 1);
        assert!(report.unified.contains("+b\n+c\n"));
    }

    #[test]
    fn test_far_apart_changes_make_two_hunks() {
        let old: String = (0..20).map(|index| format!("line{index}\n")).collect();
        let new = old
            .replace("line1\n", "changed1\n")
            .replace("line18\n", "changed18\n");
        let report = diff_text(&old, &new, 1).expect("能比较");
        assert_eq!(report.hunks.len(), 2, "{}", report.unified);
    }

    #[test]
    fn test_too_many_lines_is_1001() {
        let old: String = (0..MAX_LINES + 1)
            .map(|index| format!("{index}\n"))
            .collect();
        let err = diff_text(&old, "x\n", 3).unwrap_err();
        assert_eq!(err.code, 1001);
        assert!(err.message.contains("超过上限"), "{}", err.message);
    }

    #[test]
    fn test_diff_files_reads_through_safe_fs() {
        let (dir, fs) = sandbox("files");
        fs::write(dir.join("a.txt"), "x\ny\n").expect("写");
        fs::write(dir.join("b.txt"), "x\nz\n").expect("写");
        let report = diff_files(&fs, &dir.join("a.txt"), &dir.join("b.txt")).expect("能比较");
        assert!(!report.same);
        assert_eq!(report.added, 1);
        assert_eq!(report.removed, 1);
    }
}
