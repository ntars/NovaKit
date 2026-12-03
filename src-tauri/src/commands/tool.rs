// SPDX-License-Identifier: Apache-2.0

//! `cmd_tool_run`：通用工具执行入口（T-M1-01 扩展）。

use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct ToolResult {
    pub ok: bool,
    pub output: String,
}

#[tauri::command]
pub fn cmd_tool_run(_tool_id: String, _input: serde_json::Value) -> ToolResult {
    // TODO: 实现通用工具执行逻辑
    ToolResult { ok: true, output: String::new() }
}
