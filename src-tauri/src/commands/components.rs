// SPDX-License-Identifier: Apache-2.0

//! `cmd_components_list`：随包组件列表（T-M1-01 扩展）。

use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct ComponentsResult {
    pub components: Vec<String>,
}

#[tauri::command]
pub fn cmd_components_list() -> ComponentsResult {
    // TODO: 实现组件列表逻辑（参考 novakit_media::component）
    ComponentsResult { components: Vec::new() }
}
