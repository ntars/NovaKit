// SPDX-License-Identifier: Apache-2.0

//! `check-licenses`：SPDX 头与目录映射一致（手册 1.5/9.3）。
//!
//! 映射：`crates/**`、`src-tauri/**`、`ui/src/**`（除 `gen/`）= Apache-2.0；
//! `ui/src/gen/**` 是 `contracts/*.json` 的派生物，跟 contracts 走 MIT。
//!
//! 依赖侧：npm 的 `package-lock.json` 里出现 GPL/AGPL/SSPL 即红；
//! `cargo deny` 不在 PATH 时记 SKIP（`ci --strict` 会把它判红）。

use super::{GateReport, collect_files, display, read_lines};
use anyhow::{Result, anyhow, bail};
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

    let bundled = check_bundled(root)?;

    let denied = npm_forbidden(root)?;
    if !denied.is_empty() {
        bail!(
            "check-licenses 发现 {} 个禁用许可的 npm 包：\n  {}",
            denied.len(),
            denied.join("\n  ")
        );
    }

    finish_report(root, files.len() + bundled)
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

/// 随包分发的第三方可执行组件必须逐项登记（手册 §6.7.5 / T-M5-01 第 ⑥ 条）。
///
/// 四项硬要求：条目数固定为 2、字段齐全、许可证在白名单、许可证全文随包存在且不是空壳。
/// 第五项：每个 bundled 组件的名称必须在 NOTICE 文件中出现（§6.7 / T-M7-00）。
fn check_bundled(root: &Path) -> Result<usize> {
    const REQUIRED: usize = 2;
    let text = std::fs::read_to_string(root.join("tool/licenses.json"))?;
    let value: serde_json::Value = serde_json::from_str(&text)?;
    let allowed = string_list(&value, "allowed");
    let bundled = value
        .get("bundled")
        .and_then(|v| v.as_array())
        .ok_or_else(|| anyhow!("tool/licenses.json 缺少 bundled 段（手册 §6.7.5）"))?;
    if bundled.len() != REQUIRED {
        bail!(
            "tool/licenses.json 的 bundled 段有 {} 项，应为 {REQUIRED} 项（ffmpeg 与 7-Zip）",
            bundled.len()
        );
    }
    // T-M7-00 第 ④ 条：检查 NOTICE 中是否登记了所有 bundled 组件
    let notice_text = std::fs::read_to_string(root.join("NOTICE"))?;
    let mut problems = Vec::new();
    for item in bundled {
        if let Some(name) = item.get("name").and_then(|v| v.as_str()) {
            // 匹配 NOTICE 中的组件名（支持中英文）：ffmpeg/FFmpeg、7-Zip/7z
            let notice_lower = notice_text.to_lowercase();
            let name_lower = name.to_lowercase();
            // 检查组件名是否出现在 NOTICE 中（不区分大小写）
            if !notice_lower.contains(&name_lower) {
                problems.push(format!("bundled 组件 {name} 未在 NOTICE 中登记"));
            }
        }
    }
    if !problems.is_empty() {
        bail!(
            "NOTICE 对账失败（T-M7-00）：\n  {}",
            problems.join("\n  ")
        );
    }

    let mut problems = Vec::new();
    for item in bundled {
        problems.extend(bundled_problems(root, item, &allowed));
    }
    if !problems.is_empty() {
        bail!(
            "bundled 段有 {} 处不合规：\n  {}",
            problems.len(),
            problems.join("\n  ")
        );
    }
    Ok(bundled.len())
}

fn string_list(value: &serde_json::Value, key: &str) -> Vec<String> {
    value
        .get(key)
        .and_then(|v| v.as_array())
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// 单项检查；返回问题清单（空 = 合规）。
fn bundled_problems(root: &Path, item: &serde_json::Value, allowed: &[String]) -> Vec<String> {
    let name = item
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("<未命名>");
    let mut problems = Vec::new();
    for field in [
        "name",
        "version",
        "license",
        "url",
        "source",
        "license_file",
    ] {
        let present = item
            .get(field)
            .and_then(|v| v.as_str())
            .is_some_and(|text| !text.is_empty());
        if !present {
            problems.push(format!("bundled/{name} 缺少字段 {field}"));
        }
    }
    let used = item
        .get("used_by")
        .and_then(|v| v.as_array())
        .is_some_and(|list| !list.is_empty());
    if !used {
        problems.push(format!("bundled/{name} 的 used_by 为空"));
    }
    let license = item.get("license").and_then(|v| v.as_str()).unwrap_or("");
    if !license.is_empty() && !allowed.iter().any(|ok| ok == license) {
        problems.push(format!("bundled/{name} 的许可证 {license} 不在白名单"));
    }
    if let Some(file) = item.get("license_file").and_then(|v| v.as_str()) {
        let path = root.join(file);
        match std::fs::metadata(&path) {
            Ok(meta) if meta.len() >= 1024 => {}
            Ok(meta) => problems.push(format!(
                "bundled/{name} 的许可证全文 {file} 只有 {} 字节，像空壳",
                meta.len()
            )),
            Err(_) => problems.push(format!("bundled/{name} 的许可证全文 {file} 不存在")),
        }
    }
    problems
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
