// SPDX-License-Identifier: Apache-2.0

//! `cmd_sys_ping`：最小连通性探针。前端启动后第一件事就是调它，用来确认 IPC 桥活着。

use serde::Serialize;
use std::time::Instant;

static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();

/// 返回值形状由 `contracts/ipc.json` 的 `returns: "PingResult"` 约定。
#[derive(Debug, Serialize)]
pub struct PingResult {
    pub ok: bool,
    /// 应用版本，来自 `CARGO_PKG_VERSION`（与 workspace 版本同源）
    pub version: &'static str,
    /// 进程启动至今的毫秒数
    pub uptime_ms: u64,
}

#[tauri::command]
pub fn cmd_sys_ping() -> PingResult {
    let start = START.get_or_init(Instant::now);
    PingResult {
        ok: true,
        version: env!("CARGO_PKG_VERSION"),
        uptime_ms: start.elapsed().as_millis() as u64,
    }
}
