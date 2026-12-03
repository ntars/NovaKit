// SPDX-License-Identifier: Apache-2.0

//! `cmd_text_qr`：二维码生成/解析（T-M2-04 扩展）。

use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct QrResult {
    pub data: String,
}

#[tauri::command]
pub fn cmd_text_qr(_input: String) -> QrResult {
    // TODO: 实现二维码生成/解析逻辑
    QrResult { data: String::new() }
}
