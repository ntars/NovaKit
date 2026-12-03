// SPDX-License-Identifier: Apache-2.0

//! T-M5-06 sys.process：进程列表 + 结束进程（需二次确认）。

use super::NkError;
use novakit_core::proc::runner::{Runner, StdRunner};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize)]
pub struct ProcessResult {
    pub processes: Vec<ProcessEntry>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ProcessEntry {
    pub pid: u32,
    pub name: String,
    pub user: String,
    pub cpu_percent: f64,
    pub memory_mb: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct KillResult {
    pub pid: u32,
    pub success: bool,
    pub message: String,
}

/// 内部辅助函数：进程列表（Tauri 命令委托调用）。
pub fn do_cmd_process_list() -> Result<ProcessResult, NkError> {
    let runner = StdRunner::default();

    let output = runner.run(
        std::path::Path::new("/bin/ps"),
        &["-u".to_string(), "-o".to_string(), "pid,comm,user,%cpu,rss".to_string()],
        std::time::Duration::from_secs(10),
        256 * 1024,
    );

    let stdout = match output {
        Ok(o) => o.stdout.clone(),
        Err(_) => return Ok(ProcessResult { processes: Vec::new() }),
    };

    let mut processes = Vec::new();
    for (i, line) in stdout.lines().enumerate() {
        if i == 0 { continue; } // 跳过标题行

        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 4 { continue; }

        let pid = parts[0].parse::<u32>().unwrap_or(0);
        if pid == 0 { continue; }

        processes.push(ProcessEntry {
            pid,
            name: parts[1].to_string(),
            user: parts[2].to_string(),
            cpu_percent: parts[3].parse::<f64>().unwrap_or(0.0),
            memory_mb: parts[4].parse::<u64>().unwrap_or(0) / 1024,
        });
    }

    Ok(ProcessResult { processes })
}

/// 内部辅助函数：结束进程（Tauri 命令委托调用）。
pub fn do_cmd_process_kill(pid: u32) -> Result<KillResult, NkError> {
    let runner = StdRunner::default();

    // 检查进程是否存在
    let check = runner.run(
        std::path::Path::new("/bin/ps"),
        &["-p".to_string(), pid.to_string()],
        std::time::Duration::from_secs(5),
        256,
    );

    if check.is_err() || check.as_ref().map(|o| o.code).unwrap_or(-1) != 0 {
        return Ok(KillResult { pid, success: false, message: format!("进程 {pid} 不存在") });
    }

    // 发送 SIGTERM
    let result = runner.run(
        std::path::Path::new("/bin/kill"),
        &["-TERM".to_string(), pid.to_string()],
        std::time::Duration::from_secs(5),
        256,
    );

    match result {
        Ok(o) if o.code == 0 => Ok(KillResult { pid, success: true, message: format!("进程 {pid} 已终止") }),
        Ok(o) => Ok(KillResult { pid, success: false, message: format!("kill 退出码 {}", o.code) }),
        Err(e) => Ok(KillResult { pid, success: false, message: e.message }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_process_list_returns_data() {
        let result = do_cmd_process_list().expect("process list 应该成功");
        eprintln!("processes count: {}", result.processes.len());
        for p in &result.processes {
            eprintln!("  pid={} name={}", p.pid, p.name);
        }
    }

    #[test]
    fn test_process_kill_nonexistent() {
        let result = do_cmd_process_kill(99999).expect("kill 应返回结果");
        assert!(!result.success);
    }
}
