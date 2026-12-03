// SPDX-License-Identifier: Apache-2.0

//! T-M5-05 sys.sysinfo：系统信息 + 启动项列表（只读）。

use super::NkError;
use novakit_core::proc::runner::{Runner, StdRunner};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize)]
pub struct SysInfoResult {
    pub hostname: String,
    pub os_name: String,
    pub os_version: String,
    pub cpu_model: Option<String>,
    pub memory_gb: u64,
    pub login_items: Vec<LoginItem>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct LoginItem {
    pub path: String,
    pub hidden: bool,
}

/// 内部辅助函数：收集系统信息（Tauri 命令委托调用）。
pub fn do_cmd_sysinfo() -> Result<SysInfoResult, NkError> {
    let runner = StdRunner::default();

    fn run_one(
        runner: &StdRunner,
        bin: &str,
        args: &[&str],
    ) -> Option<String> {
        runner.run(
            std::path::Path::new(bin),
            &args.iter().map(|s| s.to_string()).collect::<Vec<String>>()[..],
            std::time::Duration::from_secs(5),
            256,
        )
        .ok()
        .map(|o| o.stdout.clone().trim().to_string())
    }

    let hostname = run_one(&runner, "/usr/bin/hostname", &[])
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".to_string());

    let os_version = run_one(&runner, "/usr/bin/sw_vers", &["-productVersion"])
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".to_string());

    let cpu_model = run_one(&runner, "/usr/sbin/sysctl", &["-n", "hw.model"])
        .filter(|s| !s.is_empty());

    let memory_gb = run_one(&runner, "/usr/sbin/sysctl", &["-n", "hw.memsize"])
        .and_then(|s| s.parse::<u64>().ok())
        .map(|b| b / 1_073_741_824)
        .unwrap_or(0);

    let login_items = collect_login_items(&runner);

    Ok(SysInfoResult {
        hostname,
        os_name: "macOS".to_string(),
        os_version,
        cpu_model,
        memory_gb,
        login_items,
    })
}

fn collect_login_items(runner: &StdRunner) -> Vec<LoginItem> {
    let output = runner.run(
        std::path::Path::new("/bin/launchctl"),
        &["list".to_string()],
        std::time::Duration::from_secs(10),
        64 * 1024,
    );

    let stdout = match output {
        Ok(o) => o.stdout.clone(),
        Err(_) => return Vec::new(),
    };

    let home = std::env::var("HOME").unwrap_or_default();
    let mut items = Vec::new();

    for line in stdout.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('-') {
            continue;
        }

        let parts: Vec<&str> = trimmed.splitn(2, ' ').collect();
        if parts.len() < 2 {
            continue;
        }

        let label = parts[0];
        if !label.starts_with("com.") && !label.starts_with("org.") {
            continue;
        }

        let hidden = trimmed.starts_with('-') || label.contains(".hidden");

        // 尝试从 plist 提取 Program
        let plist_paths = [
            format!("/Library/LaunchAgents/{label}.plist"),
            format!("{home}/Library/LaunchAgents/{label}.plist"),
        ];

        let program = plist_paths.iter().find_map(|p| {
            std::fs::read_to_string(p).ok().and_then(|content| extract_program_from_plist(&content))
        });

        if let Some(prog) = program {
            items.push(LoginItem { path: prog, hidden });
        }
    }

    items
}

pub fn extract_program_from_plist(content: &str) -> Option<String> {
    let mut in_program_args = false;
    let mut args: Vec<&str> = Vec::new();

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed == "<key>ProgramArguments</key>" {
            in_program_args = true;
            continue;
        }
        if trimmed == "</key>" {
            in_program_args = false;
            continue;
        }

        if in_program_args {
            if trimmed.starts_with("<string>") && trimmed.ends_with("</string>") {
                let val = &trimmed[8..trimmed.len() - 9];
                args.push(val);
            } else if trimmed.starts_with("</array>") {
                break;
            }
        }
    }

    args.first().map(|s| s.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sysinfo_returns_data() {
        let result = do_cmd_sysinfo().expect("sysinfo 应该成功");
        assert!(!result.hostname.is_empty());
        assert_eq!(result.os_name, "macOS");
    }

    #[test]
    fn test_extract_program_from_plist() {
        let plist = r#"<?xml version="1.0"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>ProgramArguments</key>
    <array>
        <string>/usr/local/bin/myapp</string>
        <string>--flag</string>
    </array>
</dict>
</plist>"#;

        assert_eq!(extract_program_from_plist(plist), Some("/usr/local/bin/myapp".to_string()));

        let no_program = r#"<plist version="1.0"><dict></dict></plist>"#;
        assert_eq!(extract_program_from_plist(no_program), None);
    }
}
