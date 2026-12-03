// SPDX-License-Identifier: Apache-2.0

//! `cmd_settings_get` / `cmd_settings_set`：设置读写（T-M1-01 扩展）。

use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct SettingsResult {
    pub settings: serde_json::Value,
}

#[tauri::command]
pub fn cmd_settings_get() -> SettingsResult {
    // TODO: 实现设置读取逻辑
    SettingsResult { settings: serde_json::Value::Object(serde_json::Map::new()) }
}

#[tauri::command]
pub fn cmd_settings_set(_settings: serde_json::Value) -> SettingsResult {
    // TODO: 实现设置写入逻辑
    SettingsResult { settings: serde_json::Value::Object(serde_json::Map::new()) }
}
