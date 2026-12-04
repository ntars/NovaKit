// SPDX-License-Identifier: Apache-2.0

//! file 域命令：`cmd_file_hash` / `cmd_file_dupes` / `cmd_file_rename`。
//!
//! 命令名照抄 `contracts/ipc.json`（file 域带 `cmd_` 前缀，text 域不带——契约自身口径不一致，
//! 已记 TODO，不许在这里私自统一）。
//!
//! `cmd_file_rename` 用「两步走」落实 R-NOVA-10：`rules.preview = true` 只算映射并签发一次性令牌；
//! 带 `rules.token` 再调才真改盘。令牌校验由 `novakit_core::confirm::ConfirmGate` 完成。

use novakit_core::confirm::{ConfirmGate, Ticket};
use novakit_core::error::NkError;
use novakit_core::fs::safe_fs::RealFs;
use novakit_file::archive::{self, ArchiveReport};
use novakit_file::diff::{self, DiffReport};
use novakit_file::disk::{self, DiskReport};
use novakit_file::dupes::{self, DEFAULT_MAX_DEPTH, DupReport};
use novakit_file::fixname::{self, FixCandidate};
use novakit_file::hash::{self, Algorithm, HashResult};
use novakit_file::rename::{self, RegexRule, RenamePlan, RenameReport, Rule, Template};
use novakit_file::search::{self, SearchOptions, SearchReport};
use novakit_file::split::{self, MergeReport, SplitReport};
use serde::Serialize;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::State;

/// 动作名，与命令名一致，令牌绑定它。
const RENAME_ACTION: &str = "cmd_file_rename";

#[tauri::command]
pub fn cmd_file_hash(
    fs: State<'_, Arc<RealFs>>,
    path: String,
    algorithm: Option<String>,
) -> Result<HashResult, NkError> {
    let algo = match algorithm {
        Some(a) => Algorithm::parse(&a)?,
        None => Algorithm::Blake3,
    };
    hash::hash_file(fs.inner().as_ref(), &PathBuf::from(path), algo)
}

#[tauri::command]
pub fn cmd_file_dupes(fs: State<'_, Arc<RealFs>>, root: String) -> Result<DupReport, NkError> {
    dupes::find(
        fs.inner().as_ref(),
        &[PathBuf::from(root)],
        DEFAULT_MAX_DEPTH,
    )
}

#[derive(Debug, Serialize)]
pub struct RenameOutcome {
    pub plan: RenamePlan,
    pub token: Option<String>,
    pub report: Option<RenameReport>,
}

#[tauri::command]
pub fn cmd_file_rename(
    fs: State<'_, Arc<RealFs>>,
    gate: State<'_, Arc<ConfirmGate>>,
    files: Vec<String>,
    rules: Value,
) -> Result<RenameOutcome, NkError> {
    let rule = parse_rule(&rules)?;
    let paths: Vec<PathBuf> = files.iter().map(PathBuf::from).collect();
    let plan = rename::plan(&paths, &rule)?;

    if flag(&rules, "preview") {
        let Ticket { token, .. } = gate.issue(RENAME_ACTION, &files);
        return Ok(RenameOutcome {
            plan,
            token: Some(token),
            report: None,
        });
    }

    let token = rules.get("token").and_then(Value::as_str).unwrap_or("");
    gate.verify(RENAME_ACTION, &files, token)?;
    let report = rename::execute(fs.inner().as_ref(), &plan, true)?;
    Ok(RenameOutcome {
        plan,
        token: None,
        report: Some(report),
    })
}

fn flag(rules: &Value, key: &str) -> bool {
    rules.get(key).and_then(Value::as_bool).unwrap_or(false)
}

/// `rules` 两种形态：`{pattern, replacement}` 走正则；`{pattern, start?, step?}` 走模板。
fn parse_rule(rules: &Value) -> Result<Rule, NkError> {
    let pattern = rules
        .get("pattern")
        .and_then(Value::as_str)
        .ok_or_else(|| NkError::new(1001).with_message("rules.pattern 缺失"))?;
    if let Some(replacement) = rules.get("replacement").and_then(Value::as_str) {
        return Ok(Rule::Regex(RegexRule {
            pattern: pattern.to_string(),
            replacement: replacement.to_string(),
        }));
    }
    let start = rules.get("start").and_then(Value::as_u64).unwrap_or(1);
    let step = rules.get("step").and_then(Value::as_u64).unwrap_or(1);
    if step == 0 {
        return Err(NkError::new(1001).with_message("rules.step 不能为 0"));
    }
    Ok(Rule::Template(Template {
        pattern: pattern.to_string(),
        start,
        step,
    }))
}

#[tauri::command]
pub fn cmd_file_search(
    fs: State<'_, Arc<RealFs>>,
    root: String,
    query: String,
) -> Result<SearchReport, NkError> {
    search::search(
        fs.inner().as_ref(),
        &PathBuf::from(root),
        &SearchOptions::new(query),
    )
}

#[tauri::command]
pub fn cmd_file_split(
    fs: State<'_, Arc<RealFs>>,
    path: String,
    size: f64,
) -> Result<SplitReport, NkError> {
    let source = PathBuf::from(path);
    let part_bytes = if size.is_finite() && size > 0.0 {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let value = size as u64;
        value
    } else {
        0
    };
    let dir = source
        .parent()
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf);
    split::split(fs.inner().as_ref(), &source, part_bytes, &dir)
}

#[tauri::command]
pub fn cmd_file_merge(
    fs: State<'_, Arc<RealFs>>,
    files: Vec<String>,
) -> Result<MergeReport, NkError> {
    let parts: Vec<PathBuf> = files.iter().map(PathBuf::from).collect();
    let first = parts
        .first()
        .ok_or_else(|| NkError::new(1001).with_message("没有可合并的分卷"))?;
    // `a.part001` → `a.merged`，落在同一目录。
    let target = first.with_extension("merged");
    split::merge(fs.inner().as_ref(), &parts, &target)
}

#[tauri::command]
pub fn cmd_file_disk(root: String) -> Result<DiskReport, NkError> {
    disk::analyze(
        &PathBuf::from(root),
        disk::DEFAULT_MAX_DEPTH,
        disk::DEFAULT_TOP,
    )
}

#[tauri::command]
pub fn cmd_file_diff(
    fs: State<'_, Arc<RealFs>>,
    file1: String,
    file2: String,
) -> Result<DiffReport, NkError> {
    diff::diff_files(
        fs.inner().as_ref(),
        &PathBuf::from(file1),
        &PathBuf::from(file2),
    )
}

#[derive(Debug, Serialize)]
pub struct FixOutcome {
    pub candidates: Vec<FixCandidate>,
    /// 仅预览时给：下一次带 `confirm` 再调才真改名。
    pub token: Option<String>,
}

/// `root` 必填；`confirm` 传上次返回的令牌才真正改名——两次调用之间目标可能已变，故重扫。
#[tauri::command]
pub fn cmd_file_fixname(
    fs: State<'_, Arc<RealFs>>,
    gate: State<'_, Arc<ConfirmGate>>,
    root: String,
    confirm: Option<String>,
) -> Result<FixOutcome, NkError> {
    const ACTION: &str = "cmd_file_fixname";
    let root_path = PathBuf::from(&root);
    let candidates = fixname::scan(&root_path, fixname::DEFAULT_MAX_DEPTH)?;

    match confirm.as_deref() {
        None => {
            let names: Vec<String> = candidates
                .iter()
                .map(|candidate| candidate.current.clone())
                .collect();
            let Ticket { token, .. } = gate.issue(ACTION, &names);
            Ok(FixOutcome {
                candidates,
                token: Some(token),
            })
        }
        Some(token) => {
            let names: Vec<String> = candidates
                .iter()
                .map(|candidate| candidate.current.clone())
                .collect();
            gate.verify(ACTION, &names, token)?;
            fixname::apply(fs.inner().as_ref(), &candidates, true)?;
            Ok(FixOutcome {
                candidates,
                token: None,
            })
        }
    }
}

/// `action` 目前只接受 `compress`：`files` 全是待压缩文件，归档落在第一个文件的目录。
#[tauri::command]
pub fn cmd_file_archive(action: String, files: Vec<String>) -> Result<ArchiveReport, NkError> {
    if action != "compress" {
        return Err(NkError::new(1001).with_message(format!("不支持的归档动作：{action}")));
    }
    let paths: Vec<PathBuf> = files.iter().map(PathBuf::from).collect();
    let first = paths
        .first()
        .ok_or_else(|| NkError::new(1001).with_message("没有要归档的文件"))?;
    let dir = first
        .parent()
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf);
    let stem = first
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_else(|| "archive".to_string());
    let target = dir.join(format!("{stem}.zip"));
    archive::compress(
        &novakit_core::proc::runner::StdRunner::default(),
        &target,
        &paths,
    )
}

#[tauri::command]
pub fn cmd_file_preview(
    archive_path: String,
) -> Result<Vec<novakit_file::archive::ArchiveEntry>, NkError> {
    archive::entries(
        &novakit_core::proc::runner::StdRunner::default(),
        &PathBuf::from(archive_path),
    )
}
