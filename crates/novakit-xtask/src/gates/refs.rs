// SPDX-License-Identifier: Apache-2.0

//! `check-refs`：`contracts/tools.json` 的出处可核查（手册 2.7.5/9.3）。
//!
//! 每条 ref 必须满足：
//! 1. `license` 在 `tool/licenses.json` 的 allowed 里
//! 2. `commit` 是 7–40 位十六进制，或 semver 版本号；空则必须 `why` 非空；禁 `main`/`master`/`HEAD`
//! 3. `files` 非空，或 `why` 非空
//! 4. 纯 GPL 系（含 GPL 且不含 LGPL）必须 `copied == false` 且 `why` 非空
//!
//! 另外：`crates/**/*.rs` 里的 `// REF: <id>` 必须命中 tools.json 的 ref id 或工具 id。

use super::{GateReport, collect_files, display, read_lines};
use anyhow::{Result, bail};
use std::path::Path;

const MARKER: &str = "// REF";
const NAMED_REFS_FILE: &str = "contracts/tools.json";
const WHITELIST_FILE: &str = "tool/licenses.json";

pub fn check(root: &Path) -> Result<GateReport> {
    let tools: serde_json::Value = read_json(root, NAMED_REFS_FILE)?;
    let allowed = allowed_licenses(root)?;
    let Some(tools) = tools.as_array() else {
        bail!("{NAMED_REFS_FILE} 必须是数组");
    };

    let mut state = State::default();
    for tool in tools {
        check_tool(tool, &allowed, &mut state);
    }
    state
        .problems
        .extend(core_ref_markers(root, &state.known_ids)?);

    if !state.problems.is_empty() {
        bail!(
            "check-refs 命中 {} 处问题：\n  {}",
            state.problems.len(),
            state
                .problems
                .iter()
                .take(25)
                .cloned()
                .collect::<Vec<_>>()
                .join("\n  ")
        );
    }

    let mut report = GateReport::new("check-refs", state.ref_count);
    if state.loose_commits > 0 {
        report = report.with_note(format!(
            "{} 条 ref 的 commit 是版本号而非 sha（可接受，但建议换成 7 位以上 sha）",
            state.loose_commits
        ));
    }
    Ok(report)
}

#[derive(Default)]
struct State {
    problems: Vec<String>,
    known_ids: Vec<String>,
    ref_count: usize,
    loose_commits: usize,
}

fn check_tool(tool: &serde_json::Value, allowed: &[String], state: &mut State) {
    let tool_id = tool.get("id").and_then(|v| v.as_str()).unwrap_or("<无 id>");
    state.known_ids.push(tool_id.to_string());

    let Some(refs) = tool.get("refs").and_then(|v| v.as_array()) else {
        state.problems.push(format!("{tool_id}: 缺少 refs 数组"));
        return;
    };
    if refs.is_empty() {
        state.problems.push(format!(
            "{tool_id}: refs 为空（至少 1 条，或在 ref 里写 why）"
        ));
        return;
    }
    for reference in refs {
        state.ref_count += 1;
        let ref_id = reference
            .get("id")
            .and_then(|v| v.as_str())
            .unwrap_or("<无 id>");
        state.known_ids.push(ref_id.to_string());
        check_reference(&format!("{tool_id}/{ref_id}"), reference, allowed, state);
    }
}

fn check_reference(
    label: &str,
    reference: &serde_json::Value,
    allowed: &[String],
    state: &mut State,
) {
    let why = reference.get("why").and_then(|v| v.as_str()).unwrap_or("");
    let license = reference
        .get("license")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let commit = reference
        .get("commit")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let files = reference
        .get("files")
        .and_then(|v| v.as_array())
        .map_or(0, Vec::len);
    let copied = reference
        .get("copied")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);

    check_license_rules(label, license, copied, why, allowed, state);
    check_commit(label, commit, why, state);
    if files == 0 && why.is_empty() {
        state
            .problems
            .push(format!("{label}: files 为空且没有 why"));
    }
}

fn check_license_rules(
    label: &str,
    license: &str,
    copied: bool,
    why: &str,
    allowed: &[String],
    state: &mut State,
) {
    if !allowed.iter().any(|item| item == license) {
        state
            .problems
            .push(format!("{label}: license `{license}` 不在白名单"));
    }
    let pure_gpl = license.contains("GPL") && !license.contains("LGPL");
    if pure_gpl && (copied || why.is_empty()) {
        state.problems.push(format!(
            "{label}: 纯 GPL 系源码只允许 copied=false + why 非空"
        ));
    }
}

fn check_commit(label: &str, commit: &str, why: &str, state: &mut State) {
    match classify_commit(commit) {
        CommitKind::Empty if why.is_empty() => {
            state
                .problems
                .push(format!("{label}: commit 为空且没有 why"));
        }
        CommitKind::Bad => state.problems.push(format!(
            "{label}: commit `{commit}` 既不是 7–40 位十六进制，也不是版本号"
        )),
        CommitKind::Version => state.loose_commits += 1,
        CommitKind::Empty | CommitKind::Sha => {}
    }
    if matches!(commit, "main" | "master" | "HEAD") {
        state
            .problems
            .push(format!("{label}: commit 不能写分支名 `{commit}`"));
    }
}

enum CommitKind {
    Sha,
    Version,
    Empty,
    Bad,
}

fn classify_commit(commit: &str) -> CommitKind {
    if commit.is_empty() {
        return CommitKind::Empty;
    }
    let is_sha = (7..=40).contains(&commit.len()) && commit.chars().all(|c| c.is_ascii_hexdigit());
    if is_sha {
        return CommitKind::Sha;
    }
    let looks_semver = commit
        .chars()
        .all(|c| c.is_ascii_digit() || c == '.' || c == '-')
        && commit.chars().next().is_some_and(|c| c.is_ascii_digit());
    if looks_semver {
        return CommitKind::Version;
    }
    CommitKind::Bad
}

fn allowed_licenses(root: &Path) -> Result<Vec<String>> {
    let value = read_json(root, WHITELIST_FILE)?;
    let allowed: Vec<String> = value
        .get("allowed")
        .and_then(|v| v.as_array())
        .map(|items| {
            items
                .iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    if allowed.is_empty() {
        bail!("{WHITELIST_FILE} 的 allowed 为空：白名单缺失等于没有门禁");
    }
    Ok(allowed)
}

fn read_json(root: &Path, relative: &str) -> Result<serde_json::Value> {
    let path = root.join(relative);
    let text = std::fs::read_to_string(&path)
        .map_err(|err| anyhow::anyhow!("读不到 {}：{err}", display(root, &path)))?;
    Ok(serde_json::from_str(&text)?)
}

/// `// REF: <id>` 必须命中 tools.json 的工具 id 或 ref id。
fn core_ref_markers(root: &Path, known: &[String]) -> Result<Vec<String>> {
    let mut problems = Vec::new();
    for file in collect_files(&root.join("crates"), &["rs"]) {
        let shown = display(root, &file);
        for (idx, line) in read_lines(&file).iter().enumerate() {
            let Some(rest) = line.trim().strip_prefix(MARKER) else {
                continue;
            };
            let target = rest.trim_start_matches(':').trim();
            if target.is_empty() {
                problems.push(format!("{shown}:{} `{MARKER}:` 没写 id", idx + 1));
            } else if !known.iter().any(|id| id == target) {
                problems.push(format!(
                    "{shown}:{} `{MARKER}: {target}` 不在 {NAMED_REFS_FILE} 中",
                    idx + 1
                ));
            }
        }
    }
    Ok(problems)
}
