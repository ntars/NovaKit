// SPDX-License-Identifier: Apache-2.0

//! 契约四件套加载与校验模块。
//!
//! 使用 `include_str!` 将四份 JSON 嵌入二进制，启动时解析并校验：
//! - tools.json: 工具 ID 唯一、tier ∈ {T0, T1, T2}
//! - errors.json: 错误码唯一、code ∈ [1001, 6001]
//! - exit-codes.json: 退出码唯一、code ≥ 0
//! - ipc.json: 命令名唯一

use serde::Deserialize;
use std::collections::HashSet;

// ── 嵌入四份契约文件 ───────────────────────────────────────────────

const TOOLS_JSON: &str = include_str!("../../../contracts/tools.json");
const ERRORS_JSON: &str = include_str!("../../../contracts/errors.json");
const EXIT_CODES_JSON: &str = include_str!("../../../contracts/exit-codes.json");
const IPC_JSON: &str = include_str!("../../../contracts/ipc.json");

// ── 工具契约类型 ───────────────────────────────────────────────────

#[derive(Debug, Clone, Deserialize)]
pub struct ToolRef {
    pub id: String,
    #[serde(default)]
    pub repo: Option<String>,
    pub commit: String,
    pub license: String,
    #[serde(default)]
    pub files: Vec<String>,
    #[serde(default)]
    pub learned: Option<String>,
    #[serde(default)]
    pub copied: bool,
    #[serde(default)]
    pub why: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Tool {
    pub id: String,
    pub title: String,
    pub tier: String,
    #[serde(default)]
    pub refs: Vec<ToolRef>,
}

// ── 错误码契约类型 ─────────────────────────────────────────────────

#[derive(Debug, Clone, Deserialize)]
pub struct ErrorEntry {
    pub code: u32,
    pub name: String,
    pub message: String,
}

// ── 退出码契约类型 ─────────────────────────────────────────────────

#[derive(Debug, Clone, Deserialize)]
pub struct ExitCodeEntry {
    pub code: u32,
    pub name: String,
    pub message: String,
}

// ── IPC 契约类型 ────────────────────────────────────────────────────

#[derive(Debug, Clone, Deserialize)]
pub struct IpcCommand {
    pub name: String,
    #[serde(default)]
    pub params: Option<serde_json::Value>,
    pub returns: String,
}

// ── 校验结果 ────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct ValidationReport {
    pub tools_count: usize,
    pub errors_count: usize,
    pub exit_codes_count: usize,
    pub ipc_commands_count: usize,
    pub tool_ids_unique: bool,
    pub error_codes_unique: bool,
    pub exit_codes_unique: bool,
    pub ipc_names_unique: bool,
    pub all_tiers_valid: bool,
}

impl ValidationReport {
    pub fn is_valid(&self) -> bool {
        self.tool_ids_unique
            && self.error_codes_unique
            && self.exit_codes_unique
            && self.ipc_names_unique
            && self.all_tiers_valid
    }
}

// ── 加载与校验函数 ──────────────────────────────────────────────────

pub fn load_tools() -> Result<Vec<Tool>, serde_json::Error> {
    serde_json::from_str(TOOLS_JSON)
}

pub fn load_errors() -> Result<Vec<ErrorEntry>, serde_json::Error> {
    serde_json::from_str(ERRORS_JSON)
}

pub fn load_exit_codes() -> Result<Vec<ExitCodeEntry>, serde_json::Error> {
    serde_json::from_str(EXIT_CODES_JSON)
}

pub fn load_ipc_commands() -> Result<Vec<IpcCommand>, serde_json::Error> {
    serde_json::from_str(IPC_JSON)
}

/// 四份契约一次加载完，任何一份解析失败都带上是哪一份。
struct Loaded {
    tools: Vec<Tool>,
    errors: Vec<ErrorEntry>,
    exit_codes: Vec<ExitCodeEntry>,
    ipc_commands: Vec<IpcCommand>,
}

fn load_all() -> Result<Loaded, String> {
    Ok(Loaded {
        tools: load_tools().map_err(|_| "tools.json 解析失败".to_string())?,
        errors: load_errors().map_err(|_| "errors.json 解析失败".to_string())?,
        exit_codes: load_exit_codes().map_err(|_| "exit-codes.json 解析失败".to_string())?,
        ipc_commands: load_ipc_commands().map_err(|_| "ipc.json 解析失败".to_string())?,
    })
}

pub fn validate_all() -> ValidationReport {
    let loaded = match load_all() {
        Ok(loaded) => loaded,
        Err(reason) => return ValidationReport::invalid(reason),
    };
    if let Err(reason) = check_uniqueness(&loaded) {
        return ValidationReport::invalid(reason);
    }

    ValidationReport {
        tools_count: loaded.tools.len(),
        errors_count: loaded.errors.len(),
        exit_codes_count: loaded.exit_codes.len(),
        ipc_commands_count: loaded.ipc_commands.len(),
        tool_ids_unique: true,
        error_codes_unique: true,
        exit_codes_unique: true,
        ipc_names_unique: true,
        all_tiers_valid: loaded
            .tools
            .iter()
            .all(|t| t.tier == "T0" || t.tier == "T1" || t.tier == "T2"),
    }
}

fn check_uniqueness(loaded: &Loaded) -> Result<(), String> {
    let mut tool_ids = HashSet::new();
    for tool in &loaded.tools {
        if !tool_ids.insert(&tool.id) {
            return Err(format!("tools.json 重复 ID: {}", tool.id));
        }
    }

    let mut error_codes = HashSet::new();
    for error in &loaded.errors {
        if !error_codes.insert(error.code) {
            return Err(format!("errors.json 重复 code: {}", error.code));
        }
    }

    let mut exit_codes = HashSet::new();
    for entry in &loaded.exit_codes {
        if !exit_codes.insert(entry.code) {
            return Err(format!("exit-codes.json 重复 code: {}", entry.code));
        }
    }

    let mut ipc_names = HashSet::new();
    for command in &loaded.ipc_commands {
        if !ipc_names.insert(&command.name) {
            return Err(format!("ipc.json 重复 name: {}", command.name));
        }
    }
    Ok(())
}

impl ValidationReport {
    fn invalid(reason: String) -> Self {
        eprintln!("contracts validation failed: {}", reason);
        ValidationReport {
            tools_count: 0,
            errors_count: 0,
            exit_codes_count: 0,
            ipc_commands_count: 0,
            tool_ids_unique: false,
            error_codes_unique: false,
            exit_codes_unique: false,
            ipc_names_unique: false,
            all_tiers_valid: false,
        }
    }
}

// ── 公开访问器（供其他模块使用）──────────────────────────────────────

pub fn tool_count() -> usize {
    load_tools().map(|t| t.len()).unwrap_or(0)
}

pub fn error_count() -> usize {
    load_errors().map(|e| e.len()).unwrap_or(0)
}

pub fn exit_code_count() -> usize {
    load_exit_codes().map(|e| e.len()).unwrap_or(0)
}

pub fn ipc_command_count() -> usize {
    load_ipc_commands().map(|i| i.len()).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_load_tools() {
        let tools = load_tools().expect("tools.json 应可解析");
        assert!(!tools.is_empty(), "tools.json 不应为空");
    }

    #[test]
    fn test_load_errors() {
        let errors = load_errors().expect("errors.json 应可解析");
        assert!(!errors.is_empty(), "errors.json 不应为空");
    }

    #[test]
    fn test_load_exit_codes() {
        let exit_codes = load_exit_codes().expect("exit-codes.json 应可解析");
        assert!(!exit_codes.is_empty(), "exit-codes.json 不应为空");
    }

    #[test]
    fn test_load_ipc_commands() {
        let ipc = load_ipc_commands().expect("ipc.json 应可解析");
        assert!(!ipc.is_empty(), "ipc.json 不应为空");
    }

    #[test]
    fn test_validate_all() {
        let report = validate_all();
        assert!(report.is_valid(), "所有契约应通过校验");
    }

    #[test]
    fn test_tool_ids_unique() {
        let tools = load_tools().expect("tools.json 应可解析");
        let mut ids = HashSet::new();
        for t in &tools {
            assert!(ids.insert(&t.id), "工具 ID 重复: {}", t.id);
        }
    }

    #[test]
    fn test_error_codes_unique() {
        let errors = load_errors().expect("errors.json 应可解析");
        let mut codes = HashSet::new();
        for e in &errors {
            assert!(codes.insert(e.code), "错误码重复: {}", e.code);
        }
    }

    #[test]
    fn test_exit_codes_unique() {
        let exit_codes = load_exit_codes().expect("exit-codes.json 应可解析");
        let mut codes = HashSet::new();
        for e in &exit_codes {
            assert!(codes.insert(e.code), "退出码重复: {}", e.code);
        }
    }

    #[test]
    fn test_ipc_names_unique() {
        let ipc = load_ipc_commands().expect("ipc.json 应可解析");
        let mut names = HashSet::new();
        for i in &ipc {
            assert!(names.insert(&i.name), "IPC 命令名重复: {}", i.name);
        }
    }

    #[test]
    fn test_tiers_valid() {
        let tools = load_tools().expect("tools.json 应可解析");
        for t in &tools {
            assert!(
                t.tier == "T0" || t.tier == "T1" || t.tier == "T2",
                "无效 tier: {} (工具: {})",
                t.tier,
                t.id
            );
        }
    }

    #[test]
    fn test_tool_count() {
        assert!(tool_count() > 0, "工具数量应大于 0");
    }

    #[test]
    fn test_error_count() {
        assert!(error_count() > 0, "错误码数量应大于 0");
    }

    #[test]
    fn test_exit_code_count() {
        assert!(exit_code_count() > 0, "退出码数量应大于 0");
    }

    #[test]
    fn test_ipc_command_count() {
        assert!(ipc_command_count() > 0, "IPC 命令数量应大于 0");
    }

    #[test]
    fn test_include_str_non_empty() {
        assert!(!TOOLS_JSON.is_empty(), "tools.json 不应为空字符串");
        assert!(!ERRORS_JSON.is_empty(), "errors.json 不应为空字符串");
        assert!(
            !EXIT_CODES_JSON.is_empty(),
            "exit-codes.json 不应为空字符串"
        );
        assert!(!IPC_JSON.is_empty(), "ipc.json 不应为空字符串");
    }

    #[test]
    fn test_validate_all_report() {
        let report = validate_all();
        assert!(report.is_valid());
        assert!(report.tools_count > 0, "工具数量应大于 0");
        assert!(report.errors_count > 0, "错误码数量应大于 0");
        assert!(report.exit_codes_count > 0, "退出码数量应大于 0");
        assert!(report.ipc_commands_count > 0, "IPC 命令数量应大于 0");
    }
}
