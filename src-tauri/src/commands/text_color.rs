// SPDX-License-Identifier: Apache-2.0

//! `cmd_text_color`：颜色模型转换（T-M2-05 扩展）。

use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct ColorResult {
    pub model: String,
    pub value: String,
}

#[tauri::command]
pub fn cmd_text_color(_input: String) -> ColorResult {
    // TODO: 实现颜色模型转换（HEX/RGB/HSL/CMYK）
    ColorResult { model: String::new(), value: String::new() }
}
