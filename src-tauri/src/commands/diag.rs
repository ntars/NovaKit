// SPDX-License-Identifier: Apache-2.0

//! `cmd_diag_export`：诊断信息导出（T-M1-01 扩展）。

use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct DiagResult {
    pub path: String,
}

#[tauri::command]
pub fn cmd_diag_export() -> DiagResult {
    // TODO: 实现诊断导出逻辑
    DiagResult { path: String::new() }
}
