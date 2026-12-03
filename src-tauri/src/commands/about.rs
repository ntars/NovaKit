// SPDX-License-Identifier: Apache-2.0

//! `cmd_sys_about`：应用信息（T-M1-01 扩展）。

use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct AboutResult {
    pub name: String,
    pub version: String,
    pub build_date: String,
}

#[tauri::command]
pub fn cmd_sys_about() -> AboutResult {
    AboutResult {
        name: env!("CARGO_PKG_NAME").to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        build_date: String::from("unknown"), // TODO: 构建时注入
    }
}
