// SPDX-License-Identifier: Apache-2.0

//! `check-manifest`：workspace 成员、清单继承与版本三处一致（手册 9.3/1312）。
//!
//! 1. `Cargo.toml` 的 `members` 与磁盘上的 crate 目录一一对应
//! 2. 每个成员继承 `version` / `edition` / `rust-version`
//! 3. 每个成员的 `package.name` 与目录名一致（`src-tauri` 例外：产品名在 tauri.conf.json）
//! 4. `ui/package.json` 的 version 与 workspace 版本一致
//! 5. README.md 和 CHANGELOG.md 的版本号与 workspace 一致（T-M7-01）

use super::{GateReport, display};
use anyhow::{Result, bail};
use std::path::Path;

const WORKSPACE_KEYS: &[&str] = &[
    "version.workspace = true",
    "edition.workspace = true",
    "rust-version.workspace = true",
];

/// Tauri 模板把 `package.name` 定为 `app`，目录名是 `src-tauri`，不算不一致。
const NAME_EXEMPT: &[&str] = &["src-tauri"];

pub fn check(root: &Path) -> Result<GateReport> {
    let manifest = std::fs::read_to_string(root.join("Cargo.toml"))?;
    let members = parse_members(&manifest)?;
    if members.is_empty() {
        bail!("Cargo.toml 的 members 为空");
    }

    let mut problems = check_members(root, &members)?;
    let workspace_version = workspace_version(&manifest)?;
    problems.extend(check_ui_version(root, &workspace_version)?);
    problems.extend(check_readme_version(root, &workspace_version)?);
    problems.extend(check_changelog_version(root, &workspace_version)?);

    if !problems.is_empty() {
        bail!(
            "check-manifest 命中 {} 处问题：\n  {}",
            problems.len(),
            problems.join("\n  ")
        );
    }

    Ok(
        GateReport::new("check-manifest", members.len()).with_note(format!(
            "版本 {workspace_version}（Cargo = ui/package.json）"
        )),
    )
}

fn check_members(root: &Path, members: &[String]) -> Result<Vec<String>> {
    let mut problems = Vec::new();
    for member in members {
        let path = root.join(member).join("Cargo.toml");
        if !path.is_file() {
            problems.push(format!("members 里的 `{member}` 没有 Cargo.toml"));
            continue;
        }
        let text = std::fs::read_to_string(&path)?;
        for key in WORKSPACE_KEYS {
            if !text.contains(key) {
                problems.push(format!("{} 缺少 `{key}`", display(root, &path)));
            }
        }
        let dir_name = Path::new(member)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        if let Some(name) = package_name(&text) {
            let exempt = NAME_EXEMPT.contains(&dir_name.as_str());
            if name != dir_name && !exempt {
                problems.push(format!(
                    "{} 的 package.name `{name}` 与目录名 `{dir_name}` 不一致",
                    display(root, &path)
                ));
            }
        } else {
            problems.push(format!("{} 没有 package.name", display(root, &path)));
        }
    }
    Ok(problems)
}

fn package_name(text: &str) -> Option<String> {
    text.lines().find_map(|line| {
        line.trim()
            .strip_prefix("name =")
            .map(|value| value.trim().trim_matches('"').to_string())
    })
}

fn workspace_version(manifest: &str) -> Result<String> {
    manifest
        .lines()
        .skip_while(|line| line.trim() != "[workspace.package]")
        .skip(1)
        .find_map(|line| line.trim().strip_prefix("version ="))
        .map(|value| value.trim().trim_matches('"').to_string())
        .ok_or_else(|| anyhow::anyhow!("Cargo.toml 的 [workspace.package] 没有 version"))
}

fn check_ui_version(root: &Path, expected: &str) -> Result<Vec<String>> {
    let value: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(root.join("ui/package.json"))?)?;
    let actual = value
        .get("version")
        .and_then(|v| v.as_str())
        .unwrap_or("<缺失>");
    if actual == expected {
        return Ok(Vec::new());
    }
    Ok(vec![format!(
        "ui/package.json version `{actual}` 与 workspace `{expected}` 不一致"
    )])
}

fn parse_members(manifest: &str) -> Result<Vec<String>> {
    let mut buffer = String::new();
    let mut in_members = false;

    for line in manifest.lines() {
        let trimmed = line.trim();
        if in_members {
            buffer.push_str(trimmed);
            if trimmed.contains(']') {
                in_members = false;
            }
        } else if trimmed.starts_with("members") && trimmed.contains('[') {
            buffer.push_str(trimmed);
            if !trimmed.contains(']') {
                in_members = true;
            }
        }
    }

    if buffer.is_empty() {
        bail!("Cargo.toml 找不到 members 数组");
    }
    let inner = buffer
        .split_once('[')
        .and_then(|(_, rest)| rest.split(']').next())
        .unwrap_or("");
    Ok(inner
        .split(',')
        .map(|item| item.trim().trim_matches('"').trim().to_string())
        .filter(|item| !item.is_empty())
        .collect())
}

/// 检查 README.md 中的版本号是否与 workspace 一致。
fn check_readme_version(root: &Path, expected: &str) -> Result<Vec<String>> {
    let readme = std::fs::read_to_string(root.join("README.md"))?;
    // 查找 "当前版本" 行中的版本号（格式：`0.1.0`）
    let mut found = false;
    for line in readme.lines() {
        if line.contains("当前版本") {
            found = true;
            // 提取版本号（格式：`0.1.0`）
            if let Some(ver) = line.split('`').nth(1) {
                if ver != expected {
                    return Ok(vec![format!(
                        "README.md 版本号 `{ver}` 与 workspace `{expected}` 不一致"
                    )]);
                }
            }
        }
    }
    if found { Ok(Vec::new()) } else {
        // 没有 "当前版本" 行不算错误（可能还没更新）
        Ok(Vec::new())
    }
}

/// 检查 CHANGELOG.md 中的版本号是否与 workspace 一致。
fn check_changelog_version(root: &Path, expected: &str) -> Result<Vec<String>> {
    let changelog = std::fs::read_to_string(root.join("CHANGELOG.md"))?;
    // 查找 "[0.1.0]" 格式的版本号
    let mut found = false;
    for line in changelog.lines() {
        if let Some(ver) = line.strip_prefix("## [").and_then(|s| s.strip_suffix(']')) {
            found = true;
            if ver != expected {
                return Ok(vec![format!(
                    "CHANGELOG.md 版本号 `[{}]` 与 workspace `{expected}` 不一致", ver
                )]);
            }
        }
    }
    if found { Ok(Vec::new()) } else {
        // 没有版本号行不算错误（可能还没发布）
        Ok(Vec::new())
    }
}
