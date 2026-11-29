// SPDX-License-Identifier: Apache-2.0

//! `check-licenses`：SPDX 头与目录映射一致（手册 1.5/9.3）。
//!
//! 映射：`crates/**`、`src-tauri/**`、`ui/src/**`（除 `gen/`）= Apache-2.0；
//! `ui/src/gen/**` 是 `contracts/*.json` 的派生物，跟 contracts 走 MIT。
//!
//! 依赖侧：npm 的 `package-lock.json` 里出现 GPL/AGPL/SSPL 即红；
//! `cargo deny` 不在 PATH 时记 SKIP（`ci --strict` 会把它判红）。

use super::{GateReport, collect_files, display, read_lines};
use anyhow::{Result, bail};
use std::path::Path;

const APACHE: &str = "SPDX-License-Identifier: Apache-2.0";
const MIT: &str = "SPDX-License-Identifier: MIT";
const FORBIDDEN_LICENSES: &[&str] = &["GPL-2.0", "GPL-3.0", "AGPL-3.0", "SSPL-1.0"];

pub fn check(root: &Path) -> Result<GateReport> {
    let files = source_files(root);
    let bad = check_headers(root, &files);
    if !bad.is_empty() {
        bail!(
            "check-licenses 命中 {} 处头注释问题：\n  {}",
            bad.len(),
            bad.iter()
                .take(30)
                .cloned()
                .collect::<Vec<_>>()
                .join("\n  ")
        );
    }

    let denied = npm_forbidden(root)?;
    if !denied.is_empty() {
        bail!(
            "check-licenses 发现 {} 个禁用许可的 npm 包：\n  {}",
            denied.len(),
            denied.join("\n  ")
        );
    }

    finish_report(root, files.len())
}

fn source_files(root: &Path) -> Vec<std::path::PathBuf> {
    let mut files = collect_files(&root.join("crates"), &["rs"]);
    files.extend(collect_files(&root.join("src-tauri"), &["rs"]));
    files.extend(collect_files(&root.join("ui/src"), &["ts", "tsx"]));
    files
}

fn check_headers(root: &Path, files: &[std::path::PathBuf]) -> Vec<String> {
    let mut bad = Vec::new();
    for file in files {
        let expected = expected_spdx(root, file);
        let head: String = read_lines(file)
            .into_iter()
            .take(5)
            .collect::<Vec<_>>()
            .join("\n");
        if !head.contains(expected) {
            bad.push(format!(
                "{} 缺少 `{expected}`（应在文件前 5 行）",
                display(root, file)
            ));
        }
        let wrong = if expected == APACHE { MIT } else { APACHE };
        if head.contains(wrong) {
            bad.push(format!(
                "{} 的 SPDX 头与目录映射冲突（应为 `{expected}`）",
                display(root, file)
            ));
        }
    }
    bad
}

fn finish_report(root: &Path, file_count: usize) -> Result<GateReport> {
    let mut report = GateReport::new("check-licenses", file_count);
    if which("cargo-deny").is_none() {
        report = report
            .with_note("SKIP: cargo-deny 未安装（cargo install cargo-deny）；依赖树许可扫描未执行");
        return Ok(report);
    }
    let status = std::process::Command::new("cargo")
        .args(["deny", "check", "licenses"])
        .current_dir(root)
        .status()?;
    if !status.success() {
        bail!("cargo deny check licenses 未通过");
    }
    Ok(report)
}

fn expected_spdx(root: &Path, file: &Path) -> &'static str {
    let relative = file.strip_prefix(root).unwrap_or(file);
    if relative.starts_with("ui/src/gen") {
        MIT
    } else {
        APACHE
    }
}

/// 扫 package-lock.json 的 license 字段；返回违规包名。
fn npm_forbidden(root: &Path) -> Result<Vec<String>> {
    let path = root.join("ui/package-lock.json");
    if !path.is_file() {
        return Ok(Vec::new());
    }
    let value: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path)?)?;
    let mut hits = Vec::new();
    if let Some(packages) = value.get("packages").and_then(|v| v.as_object()) {
        for (name, meta) in packages {
            let Some(license) = meta.get("license").and_then(|v| v.as_str()) else {
                continue;
            };
            if FORBIDDEN_LICENSES.iter().any(|bad| license.contains(bad)) {
                hits.push(format!("{name} → {license}"));
            }
        }
    }
    Ok(hits)
}

fn which(name: &str) -> Option<std::path::PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
}
