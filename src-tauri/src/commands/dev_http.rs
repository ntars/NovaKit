// SPDX-License-Identifier: Apache-2.0

//! `cmd_dev_http`：HTTP 请求（T-M1-05 扩展）。
//! 注意：零网络面约束下，此命令仅用于本地调试（localhost），不发起外部请求。

use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct HttpResult {
    pub status: u16,
    pub body: String,
}

#[tauri::command]
pub fn cmd_dev_http(_method: String, _url: String) -> HttpResult {
    // TODO: 实现本地 HTTP 请求（仅 localhost，不发起外部请求）
    HttpResult { status: 200, body: String::new() }
}
