// SPDX-License-Identifier: Apache-2.0

//! 七条静态门禁（手册 9.3）。`ci` 是聚合器，`--strict` 下任何 SKIP 判红。
//!
//! 约定：每个 gate 返回 `GateReport`；命中违规直接 `bail!`（带文件:行），
//! 无法执行的检查返回 `note` 并在 strict 模式下由 `ci` 判红。

pub mod docs;
pub mod licenses;
pub mod manifest;
pub mod refs;
pub mod size;
pub mod skips;
pub mod ui;

/// 一条门禁的执行结果。
#[derive(Debug, Clone)]
pub struct GateReport {
    pub gate: &'static str,
    /// 实际检查的条目数（文件数 / 依赖数 / 契约条目数）
    pub checked: usize,
    /// 需要人看的说明（含 SKIP 原因）
    pub notes: Vec<String>,
}

impl GateReport {
    #[must_use]
    pub fn new(gate: &'static str, checked: usize) -> Self {
        Self {
            gate,
            checked,
            notes: Vec::new(),
        }
    }

    #[must_use]
    pub fn with_note(mut self, note: impl Into<String>) -> Self {
        self.notes.push(note.into());
        self
    }

    #[must_use]
    pub fn skipped(&self) -> bool {
        self.notes.iter().any(|n| n.starts_with("SKIP"))
    }
}

/// 递归收集指定扩展名的文件（隐藏目录与构建产物跳过）。
pub fn collect_files(dir: &std::path::Path, exts: &[&str]) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    walk(dir, exts, &mut out);
    out.sort();
    out
}

fn walk(dir: &std::path::Path, exts: &[&str], out: &mut Vec<std::path::PathBuf>) {
    if !dir.is_dir() {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if path.is_dir() {
            if name == "node_modules" || name == "target" || name == "dist" || name == ".git" {
                continue;
            }
            walk(&path, exts, out);
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| exts.contains(&e))
        {
            out.push(path);
        }
    }
}

/// 读文件并保持行号，供违规报告使用。
pub fn read_lines(path: &std::path::Path) -> Vec<String> {
    std::fs::read_to_string(path)
        .map(|text| text.lines().map(str::to_string).collect())
        .unwrap_or_default()
}

/// 相对仓库根的展示路径。
pub fn display(root: &std::path::Path, path: &std::path::Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .display()
        .to_string()
}
