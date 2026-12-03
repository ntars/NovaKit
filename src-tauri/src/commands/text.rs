// SPDX-License-Identifier: Apache-2.0

//! `cmd_text_json`：契约 `contracts/ipc.json` 中 `params: {input}` / `returns: "JsonResult"`。
//!
//! 命令体只做一件：把 `input` 交给 `novakit_text::json::analyze`，错误原样抛 `NkError`。

use novakit_core::error::NkError;
use novakit_core::fs::safe_fs::RealFs;
use novakit_core::settings::{FileSettingsStore, SettingsStore};
use novakit_text::codec::{CodecResult, variants};
use novakit_text::editor::{TextDocument, open as open_document};
use novakit_text::json::{JsonResult, analyze};
use novakit_text::markdown::{MarkdownDocument, render as render_markdown};
use novakit_text::regex_tool::{RegexResult, parse_request, run as run_regex};
use std::path::Path;
use std::sync::Arc;

#[tauri::command]
pub fn cmd_text_json(input: String) -> Result<JsonResult, NkError> {
    analyze(&input)
}

/// 契约 `cmd_text_codec` 只有 `input`，所以一次转出四种编码，由前端选。
#[tauri::command]
pub fn cmd_text_codec(input: String) -> Result<CodecResult, NkError> {
    Ok(variants(&input))
}

/// 契约 `cmd_text_regex` 只有 `input`，约定它是 `{"pattern","text"}` 的 JSON。
#[tauri::command]
pub fn cmd_text_regex(input: String) -> Result<RegexResult, NkError> {
    let (pattern, text) = parse_request(&input)?;
    run_regex(&pattern, &text)
}

/// 契约 `cmd_text_editor` 只有 `path`：打开文本文件，上限取 settings 的 `maxOpenFileMB`。
/// 保存走库函数 `editor::save`（契约暂无 `content` 参数，见 docs/TODO.md）。
#[tauri::command]
pub fn cmd_text_editor(
    path: String,
    fs: tauri::State<'_, Arc<RealFs>>,
    store: tauri::State<'_, Arc<FileSettingsStore>>,
) -> Result<TextDocument, NkError> {
    let max_mb = store.get().limits.max_open_file_mb;
    open_document(fs.inner().as_ref(), Path::new(&path), max_mb)
}

/// 契约 `cmd_text_markdown` 只有 `path`：读文件后返回渲染指令（不是 HTML）。
#[tauri::command]
pub fn cmd_text_markdown(
    path: String,
    fs: tauri::State<'_, Arc<RealFs>>,
    store: tauri::State<'_, Arc<FileSettingsStore>>,
) -> Result<MarkdownDocument, NkError> {
    let max_mb = store.get().limits.max_open_file_mb;
    let doc = open_document(fs.inner().as_ref(), Path::new(&path), max_mb)?;
    Ok(render_markdown(&doc.content))
}
