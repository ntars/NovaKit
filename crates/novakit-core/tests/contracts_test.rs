// SPDX-License-Identifier: Apache-2.0

use novakit_core::contracts::{
    load_errors, load_exit_codes, load_ipc_commands, load_tools, validate_all,
};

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
    let mut ids: std::collections::HashSet<&str> = std::collections::HashSet::new();
    for t in &tools {
        assert!(ids.insert(&t.id), "工具 ID 重复: {}", t.id);
    }
}

#[test]
fn test_error_codes_unique() {
    let errors = load_errors().expect("errors.json 应可解析");
    let mut codes: std::collections::HashSet<u32> = std::collections::HashSet::new();
    for e in &errors {
        assert!(codes.insert(e.code), "错误码重复: {}", e.code);
    }
}

#[test]
fn test_exit_codes_unique() {
    let exit_codes = load_exit_codes().expect("exit-codes.json 应可解析");
    let mut codes: std::collections::HashSet<u32> = std::collections::HashSet::new();
    for e in &exit_codes {
        assert!(codes.insert(e.code), "退出码重复: {}", e.code);
    }
}

#[test]
fn test_ipc_names_unique() {
    let ipc = load_ipc_commands().expect("ipc.json 应可解析");
    let mut names: std::collections::HashSet<&str> = std::collections::HashSet::new();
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
    assert!(
        novakit_core::contracts::tool_count() > 0,
        "工具数量应大于 0"
    );
}

#[test]
fn test_error_count() {
    assert!(
        novakit_core::contracts::error_count() > 0,
        "错误码数量应大于 0"
    );
}

#[test]
fn test_exit_code_count() {
    assert!(
        novakit_core::contracts::exit_code_count() > 0,
        "退出码数量应大于 0"
    );
}

#[test]
fn test_ipc_command_count() {
    assert!(
        novakit_core::contracts::ipc_command_count() > 0,
        "IPC 命令数量应大于 0"
    );
}
