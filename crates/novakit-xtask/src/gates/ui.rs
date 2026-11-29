// SPDX-License-Identifier: Apache-2.0

//! `check-ui`：前端越权与构建期越界（手册 9.3）。
//!
//! 规则一：`ui/src/**` 不得出现 `fetch(`、`XMLHttpRequest`、`localStorage`、`indexedDB`、
//! `@tauri-apps/plugin-fs`、`@tauri-apps/plugin-shell`。
//! 规则二：`ui/src/**` 不得 `import` 任何 `node:*` 模块。

use super::{GateReport, collect_files, display, read_lines};
use anyhow::{Result, bail};
use std::path::Path;

/// 越权符号：命中即红。注释里也不许出现——避免「示例代码被复制上线」。
const FORBIDDEN_SYMBOLS: &[&str] = &[
    "fetch(",
    "XMLHttpRequest",
    "localStorage",
    "indexedDB",
    "@tauri-apps/plugin-fs",
    "@tauri-apps/plugin-shell",
];

const NODE_IMPORT_MARKERS: &[&str] = &[
    "from \"node:",
    "from 'node:",
    "require(\"node:",
    "require('node:",
];

pub fn check(root: &Path) -> Result<GateReport> {
    let files = collect_files(&root.join("ui/src"), &["ts", "tsx", "js", "jsx"]);
    if files.is_empty() {
        bail!("check-ui 找不到 ui/src 下的源文件：目录结构被破坏了吗？");
    }

    let mut violations = Vec::new();
    for file in &files {
        let shown = display(root, file);
        for (idx, line) in read_lines(file).iter().enumerate() {
            for symbol in FORBIDDEN_SYMBOLS {
                if line.contains(symbol) {
                    violations.push(format!("{shown}:{} 出现越权符号 `{symbol}`", idx + 1));
                }
            }
            for marker in NODE_IMPORT_MARKERS {
                if line.contains(marker) {
                    violations.push(format!("{shown}:{} 引用了 node: 模块", idx + 1));
                }
            }
        }
    }

    if !violations.is_empty() {
        let listed = violations
            .iter()
            .take(20)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n  ");
        bail!(
            "check-ui 命中 {} 处越权（前端只许渲染，网络/存储/文件全部走 Rust）：\n  {}",
            violations.len(),
            listed
        );
    }

    Ok(GateReport::new("check-ui", files.len()))
}
