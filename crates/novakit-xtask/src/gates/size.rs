// SPDX-License-Identifier: Apache-2.0

//! `check-size`：行数、函数长度与依赖预算（手册 9.3/9.6）。
//!
//! - 单 `.rs` ≤ 500 行；单函数 ≤ 60 行
//! - 单 `.tsx` ≤ 300 行
//! - 直接依赖：Rust ≤ 35，TS ≤ 12
//!
//! 函数长度按「起始缩进 → 同缩进 `}`」粗算，对 `impl` 内方法与自由函数都成立；
//! 宏生成的代码不在源码里，不参与统计。

use super::{GateReport, collect_files, display, read_lines};
use anyhow::{Result, bail};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const MAX_RS_LINES: usize = 500;
const MAX_FN_LINES: usize = 60;
const MAX_TSX_LINES: usize = 300;
const MAX_RUST_DEPS: usize = 35;
const MAX_TS_DEPS: usize = 12;

pub fn check(root: &Path) -> Result<GateReport> {
    let mut files = collect_files(&root.join("crates"), &["rs"]);
    files.extend(collect_files(&root.join("src-tauri/src"), &["rs"]));
    let tsx = collect_files(&root.join("ui/src"), &["tsx"]);

    let mut problems = check_rs_files(root, &files);
    problems.extend(check_tsx_files(root, &tsx));

    let rust_deps = rust_dependencies(root)?;
    let ts_deps = ts_dependencies(root)?;
    if rust_deps.len() > MAX_RUST_DEPS {
        problems.push(format!(
            "Rust 直接依赖 {} 个，超过 {MAX_RUST_DEPS}",
            rust_deps.len()
        ));
    }
    if ts_deps > MAX_TS_DEPS {
        problems.push(format!("TS 直接依赖 {ts_deps} 个，超过 {MAX_TS_DEPS}"));
    }

    if !problems.is_empty() {
        bail!(
            "check-size 命中 {} 处超预算：\n  {}",
            problems.len(),
            problems
                .iter()
                .take(20)
                .cloned()
                .collect::<Vec<_>>()
                .join("\n  ")
        );
    }

    Ok(GateReport::new("check-size", files.len() + tsx.len())
        .with_note(format!("Rust 依赖 {} / TS 依赖 {ts_deps}", rust_deps.len())))
}

fn check_rs_files(root: &Path, files: &[PathBuf]) -> Vec<String> {
    let mut problems = Vec::new();
    for file in files {
        let shown = display(root, file);
        let lines = read_lines(file);
        if lines.len() > MAX_RS_LINES {
            problems.push(format!(
                "{shown} 共 {} 行，超过 {MAX_RS_LINES} 行",
                lines.len()
            ));
        }
        for (name, start, len) in long_functions(&lines) {
            if len > MAX_FN_LINES {
                problems.push(format!(
                    "{shown}:{} 函数 `{name}` 有 {len} 行，超过 {MAX_FN_LINES} 行",
                    start + 1
                ));
            }
        }
    }
    problems
}

fn check_tsx_files(root: &Path, files: &[PathBuf]) -> Vec<String> {
    files
        .iter()
        .filter_map(|file| {
            let len = read_lines(file).len();
            (len > MAX_TSX_LINES).then(|| {
                format!(
                    "{} 共 {len} 行，超过 {MAX_TSX_LINES} 行",
                    display(root, file)
                )
            })
        })
        .collect()
}

/// 返回 `(函数名, 起始行号(0-based), 行数)`。
fn long_functions(lines: &[String]) -> Vec<(String, usize, usize)> {
    let mut out = Vec::new();
    let mut idx = 0;
    while idx < lines.len() {
        let Some(name) = fn_signature(&lines[idx]) else {
            idx += 1;
            continue;
        };
        let end = fn_end(lines, idx);
        out.push((name, idx, end - idx + 1));
        idx = end + 1;
    }
    out
}

fn fn_end(lines: &[String], start: usize) -> usize {
    let indent = indent_of(&lines[start]);
    let mut end = start;
    for (offset, line) in lines.iter().enumerate().skip(start + 1) {
        if line.trim() == "}" && indent_of(line) <= indent {
            return offset;
        }
        if !line.trim().is_empty() && indent_of(line) < indent {
            return offset.saturating_sub(1);
        }
        end = offset;
    }
    end
}

fn fn_signature(line: &str) -> Option<String> {
    let trimmed = line.trim_start();
    if trimmed.starts_with("//") || trimmed.starts_with('#') {
        return None;
    }
    let at = line.find("fn ")?;
    let name: String = line[at + 3..]
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect();
    if name.is_empty() { None } else { Some(name) }
}

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

fn rust_dependencies(root: &Path) -> Result<BTreeSet<String>> {
    let mut deps = BTreeSet::new();
    let mut manifests = collect_files(&root.join("crates"), &["toml"]);
    for extra in ["Cargo.toml", "src-tauri/Cargo.toml"] {
        let path = root.join(extra);
        if path.is_file() {
            manifests.push(path);
        }
    }

    for manifest in manifests {
        let text = std::fs::read_to_string(&manifest)?;
        let mut in_deps = false;
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with('[') {
                in_deps = trimmed == "[dependencies]"
                    || trimmed == "[build-dependencies]"
                    || trimmed == "[dev-dependencies]";
                continue;
            }
            if !in_deps || trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            if let Some((key, _)) = trimmed.split_once('=') {
                deps.insert(key.trim().to_string());
            }
        }
    }
    Ok(deps)
}

fn ts_dependencies(root: &Path) -> Result<usize> {
    let text = std::fs::read_to_string(root.join("ui/package.json"))?;
    let value: serde_json::Value = serde_json::from_str(&text)?;
    let count = ["dependencies", "devDependencies"]
        .iter()
        .filter_map(|key| value.get(key).and_then(|v| v.as_object()))
        .map(serde_json::Map::len)
        .sum();
    Ok(count)
}
