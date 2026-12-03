// SPDX-License-Identifier: Apache-2.0

//! `cmd_text_timestamp`：时间戳转换（T-M2-03 扩展）。

use serde::Serialize;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Serialize)]
pub struct TimestampResult {
    pub iso8601: String,
    pub readable: String,
}

#[tauri::command]
pub fn cmd_text_timestamp(timestamp: u64) -> TimestampResult {
    let dt = UNIX_EPOCH + std::time::Duration::from_secs(timestamp);
    let system_time: SystemTime = dt.into();
    let _elapsed = system_time.duration_since(SystemTime::now()).unwrap_or_default();
    TimestampResult {
        iso8601: format!("{}", system_time.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()),
        readable: format!("{} seconds since epoch", timestamp),
    }
}
