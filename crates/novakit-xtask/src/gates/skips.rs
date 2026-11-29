// SPDX-License-Identifier: Apache-2.0

//! `check-skips`：`#[ignore]` / `it.skip` / `describe.skip` 计数必须为 0（手册 9.3）。
//!
//! 跳过等于假绿：发布前没人会回头看那些被跳过的用例。

use super::{GateReport, collect_files, display};
use anyhow::{Result, bail};
use std::path::Path;

/// 标记拆成两段构造：本文件自己也在扫描范围内，写字面量会让门禁扫到自己。
fn markers() -> Vec<String> {
    vec![
        format!("#[{}{}", "ig", "nore]"),
        format!("#[{}{} =", "ig", "nore"),
        format!("{}skip(", "it."),
        format!("{}skip(", "describe."),
        format!("{}skip(", "test."),
    ]
}

pub fn check(root: &Path) -> Result<GateReport> {
    let mut files = collect_files(&root.join("crates"), &["rs", "ts", "tsx"]);
    files.extend(collect_files(&root.join("ui/src"), &["ts", "tsx"]));
    files.extend(collect_files(&root.join("src-tauri/src"), &["rs"]));

    let markers = markers();
    let mut hits = Vec::new();
    for file in &files {
        let text = std::fs::read_to_string(file).unwrap_or_default();
        for (idx, line) in text.lines().enumerate() {
            let trimmed = line.trim_start();
            if trimmed.starts_with("//") {
                continue;
            }
            for marker in &markers {
                if trimmed.contains(marker.as_str()) {
                    hits.push(format!("{}:{} 含 `{marker}`", display(root, file), idx + 1));
                }
            }
        }
    }

    if !hits.is_empty() {
        bail!(
            "check-skips 发现 {} 处跳过标记（计数必须为 0）：\n  {}",
            hits.len(),
            hits.join("\n  ")
        );
    }

    Ok(GateReport::new("check-skips", files.len()))
}
