// SPDX-License-Identifier: Apache-2.0

//! `cmd_job_start` / `cmd_job_cancel`：作业生命周期管理（T-M1-01 扩展）。

use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct JobResult {
    pub job_id: String,
    pub status: String,
}

#[derive(Debug, Serialize)]
pub struct CancelResult {
    pub ok: bool,
}

#[tauri::command]
pub fn cmd_job_start(_tool_id: String, _spec: serde_json::Value) -> JobResult {
    // TODO: 实现作业启动逻辑
    JobResult { job_id: String::new(), status: "created".to_string() }
}

#[tauri::command]
pub fn cmd_job_cancel(_job_id: String) -> CancelResult {
    // TODO: 实现作业取消逻辑
    CancelResult { ok: true }
}
