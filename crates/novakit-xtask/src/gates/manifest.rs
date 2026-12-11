// SPDX-License-Identifier: MIT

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

/// 检查 CHANGELOG.md 顶部的版本号是否与 workspace 一致。
///
/// 只比**第一条**版本标题：CHANGELOG 按版本倒序，第一条就是本次发布。
///
/// 早先的实现遍历所有标题并要求每条都等于 workspace 版本，取号用的是
/// `strip_prefix("## [")` + `strip_suffix(']')`——而真实标题是
/// `## [0.1.0] - 2026-11-26`，行尾不是 `]`，于是**一条都匹配不上**，
/// `found` 恒为 false，这道门禁从落地起一次也没红过：0.1.0 顶在 1.0.0
/// 的仓库里照样 PASS。带日期是 Keep a Changelog 的标准写法，所以修的是
/// 取号方式，不是要求改文档格式。
fn check_changelog_version(root: &Path, expected: &str) -> Result<Vec<String>> {
    let changelog = std::fs::read_to_string(root.join("CHANGELOG.md"))?;
    let Some(top) = first_version_heading(&changelog) else {
        // 没有版本标题不算错误（可能还没发布）
        return Ok(Vec::new());
    };
    if top == expected {
        Ok(Vec::new())
    } else {
        Ok(vec![format!(
            "CHANGELOG.md 顶部版本 `[{top}]` 与 workspace `{expected}` 不一致"
        )])
    }
}

/// 取第一条 `## [x.y.z]` 标题里的版本号。
///
/// 认 `## [1.0.0]` 与 `## [1.0.0] - 2026-12-11` 两种写法；`## [未发布]`
/// 这类非三段数字的标题跳过，继续往下找。
fn first_version_heading(changelog: &str) -> Option<String> {
    changelog.lines().find_map(|line| {
        let rest = line.trim_start().strip_prefix("## [")?;
        let end = rest.find(']')?;
        let ver = &rest[..end];
        if !is_semver(ver) {
            return None;
        }
        // 标题右边只允许是空、`-` 或 `—` 起头的日期；`## [1.0.0] 见下`
        // 这种不是版本标题，别当成版本。
        let after = rest[end + 1..].trim_start();
        let ok = after.is_empty() || after.starts_with('-') || after.starts_with('—');
        ok.then(|| ver.to_string())
    })
}

/// 三段纯数字，与全局版本规则一致：正式版不带 `v`、不带后缀。
fn is_semver(v: &str) -> bool {
    let parts: Vec<&str> = v.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::first_version_heading;

    #[test]
    fn picks_dated_top_heading() {
        let text = "# 变更日志\n\n## [1.0.0] - 2026-12-11\n\n## [0.1.0] - 2026-11-26\n";
        assert_eq!(first_version_heading(text).as_deref(), Some("1.0.0"));
    }

    #[test]
    fn picks_bare_heading() {
        assert_eq!(
            first_version_heading("## [1.2.3]\n"),
            Some("1.2.3".to_string())
        );
    }

    #[test]
    fn skips_unreleased_heading() {
        let text = "## [未发布]\n\n## [1.0.0] - 2026-12-11\n";
        assert_eq!(first_version_heading(text).as_deref(), Some("1.0.0"));
    }

    #[test]
    fn rejects_prefix_suffixed_version() {
        // 预发布后缀不是正式版本号，按全局规则不认。
        assert_eq!(first_version_heading("## [1.0.0-rc.1] - 2026-12-11\n"), None);
        assert_eq!(first_version_heading("## [v1.0.0] - 2026-12-11\n"), None);
    }

    #[test]
    fn ignores_non_version_bracket_heading() {
        let text = "## [1.0.0] 见下方说明\n\n## [1.0.0] - 2026-12-11\n";
        assert_eq!(first_version_heading(text).as_deref(), Some("1.0.0"));
    }
}
