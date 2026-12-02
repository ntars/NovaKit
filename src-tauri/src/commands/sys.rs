// SPDX-License-Identifier: Apache-2.0

//! sys 域命令：`sys_picker`（T-M4-05 取色）、`sys_capture`（T-M4-06 截图）。
//! T-M5-05 sys.sysinfo、T-M5-06 sys.process、T-M5-07 sys.notes。

mod sys_picker_mod;
mod sys_capture_mod;
mod sys_info_mod;
mod sys_process_mod;
mod sys_notes_mod;

use novakit_core::error::NkError;
use novakit_core::proc::runner::StdRunner;
use novakit_image::annotate::Annotation;
use novakit_image::capture::{self, CaptureResult};

/// 四舍五入到两位小数。
pub fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

// Re-export types for lib.rs registration (structs only, no fn aliases).
pub use sys_picker_mod::PickerResult;
pub use sys_capture_mod::CaptureOut;
pub use sys_info_mod::{SysInfoResult, LoginItem};
pub use sys_process_mod::{ProcessResult, ProcessEntry, KillResult};
pub use sys_notes_mod::{NoteEntry, NotesResult};

// Test helpers.
pub use sys_notes_mod::reset_notes_counter;
pub use sys_info_mod::extract_program_from_plist;

// T-M4-05 sys_picker：颜色模型规范化（HEX/RGB/HSL 互转 + WCAG 对比度）。
#[tauri::command]
pub fn sys_picker(color: Option<String>) -> Result<PickerResult, NkError> {
    let color = match color {
        Some(c) => novakit_image::picker::Color {
            hex: c,
            rgb: novakit_image::picker::Rgb { r: 0, g: 0, b: 0 },
            hsl: novakit_image::picker::Hsl { h: 0.0, s: 0.0, l: 0.0 },
        },
        None => return Err(NkError::new(1001).with_message("系统取色器不可用".to_string())),
    };
    sys_picker_mod::do_sys_picker(Some(color.hex))
}

// T-M4-06 sys_capture：抓一张屏，叠加标注后落盘 png。
#[tauri::command]
pub fn sys_capture(
    target: Option<String>,
    annotations: Option<serde_json::Value>,
) -> Result<CaptureOut, NkError> {
    let destination = sys_capture_mod::resolve_target(target)?;
    let items: Vec<Annotation> = match annotations {
        None | Some(serde_json::Value::Null) => Vec::new(),
        Some(value) => serde_json::from_value(value).map_err(|error| {
            novakit_image::invalid_input(format!("annotations 不是合法的标注数组：{error}"))
        })?,
    };
    let runner = StdRunner::default();
    let result: CaptureResult = capture::capture(&runner, &destination, 
        items.as_slice())?;
    Ok(CaptureOut {
        path: result.path.to_string(),
        bytes: result.bytes,
        width: result.width,
        height: result.height,
        annotations: items.len(),
        capability: "screencapture",
    })
}

fn resolve_target(target: Option<String>) -> Result<std::path::PathBuf, NkError> {
    match target {
        Some(path) => Ok(std::path::PathBuf::from(path)),
        None => {
            let home = std::env::var("HOME").map_err(|_| NkError::new(1001).with_message("拿不到 HOME".to_string()))?;
            let dir = std::path::PathBuf::from(home).join("Pictures").join("NovaKit");
            std::fs::create_dir_all(&dir).map_err(|e| NkError::new(1001).with_message(format!("创建目录失败：{e}")))?;
            Ok(dir.join(format!("shot-{}.png", sys_capture_mod::now_millis())))
        }
    }
}

// T-M5-05 sys.sysinfo：系统信息 + 启动项列表（只读）。
#[tauri::command]
pub fn cmd_sysinfo() -> Result<SysInfoResult, NkError> {
    sys_info_mod::do_cmd_sysinfo()
}

// T-M5-06 sys.process：进程列表 + 结束进程（需二次确认）。
#[tauri::command]
pub fn cmd_process_list() -> Result<ProcessResult, NkError> {
    sys_process_mod::do_cmd_process_list()
}

#[tauri::command]
pub fn cmd_process_kill(pid: u32) -> Result<KillResult, NkError> {
    sys_process_mod::do_cmd_process_kill(pid)
}

// T-M5-07 sys.notes：便签待办，本地存储，无同步。
#[tauri::command]
pub fn cmd_notes_list() -> Result<NotesResult, NkError> {
    sys_notes_mod::do_cmd_notes_list()
}

#[tauri::command]
pub fn cmd_notes_create(title: String, body: String) -> Result<NoteEntry, NkError> {
    sys_notes_mod::do_cmd_notes_create(title, body)
}

#[tauri::command]
pub fn cmd_notes_delete(id: String) -> Result<NoteEntry, NkError> {
    sys_notes_mod::do_cmd_notes_delete(id)
}

#[tauri::command]
pub fn cmd_notes_export() -> Result<String, NkError> {
    sys_notes_mod::do_cmd_notes_export()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_picker_normalizes_all_three_notations() {
        let result = sys_picker(Some("#1E90FF".to_string())).expect("合法");
        assert_eq!(result.hex, "#1e90ff");
        assert_eq!(result.rgb.css, "rgb(30, 144, 255)");
        assert!((result.hsl.h - 209.6).abs() < 0.01, "{:?}", result.hsl);
        assert_eq!(result.hsl.s, 100.0);
        assert_eq!(result.hsl.l, 55.88);
        assert_eq!(result.hsl.css, "hsl(209.6, 100%, 55.88%)");
        assert!(result.contrast_on_white > 1.0 && result.contrast_on_white < 21.0);
        assert_eq!(result.capability, "color-model");
    }

    #[test]
    fn test_picker_without_hex_is_1001_and_says_why() {
        let error = sys_picker(None).unwrap_err();
        assert_eq!(error.code, 1001);
        assert!(error.message.contains("系统取色器"), "{}", error.message);
        assert_eq!(sys_picker(Some("nope".to_string())).unwrap_err().code, 1001);
    }

    #[test]
    fn test_sysinfo_returns_data() {
        let result = cmd_sysinfo().expect("sysinfo 应该成功");
        assert!(!result.hostname.is_empty());
        assert_eq!(result.os_name, "macOS");
    }

    #[test]
    fn test_process_list_returns_data() {
        let result = cmd_process_list().expect("process list 应该成功");
        eprintln!("processes count: {}", result.processes.len());
        for p in &result.processes {
            eprintln!("  pid={} name={}", p.pid, p.name);
        }
    }

    #[test]
    fn test_process_kill_nonexistent() {
        let result = cmd_process_kill(99999).expect("kill 应返回结果");
        assert!(!result.success);
    }

    #[test]
    fn test_notes_crud() {
        reset_notes_counter();
        let tmp = std::env::temp_dir();
        // 使用 "sys-" 前缀确保与 sys_notes_mod.rs 的测试文件不冲突
        let test_file = format!("{}/novakit-test-sys-crud.json", tmp.display());
        sys_notes_mod::set_test_file_path(std::path::PathBuf::from(&test_file));
        sys_notes_mod::cleanup_test_file();

        let note1 = cmd_notes_create("测试便签".to_string(), "这是内容".to_string()).expect("创建成功");
        assert!(note1.id.starts_with("note-"), "ID 格式应为 note-N");

        let list = cmd_notes_list().expect("list 成功").notes;
        assert_eq!(list.len(), 1);

        let exported = cmd_notes_export().expect("export 成功");
        assert!(exported.contains("测试便签"));

        let deleted = cmd_notes_delete(note1.id.clone()).expect("删除成功");
        assert_eq!(deleted.title, "测试便签");

        let err = cmd_notes_delete(note1.id).err().expect("重复删除应报错");
        assert_eq!(err.code, 1001);

        sys_notes_mod::cleanup_test_file();
    }

    #[test]
    fn test_notes_rejects_empty_title() {
        reset_notes_counter();
        let tmp = std::env::temp_dir();
        // 使用 "sys-" 前缀确保与 sys_notes_mod.rs 的测试文件不冲突
        let test_file = format!("{}/novakit-test-sys-empty.json", tmp.display());
        sys_notes_mod::set_test_file_path(std::path::PathBuf::from(&test_file));
        sys_notes_mod::cleanup_test_file();

        let err = cmd_notes_create("  ".to_string(), "body".to_string()).err().expect("应报错");
        assert_eq!(err.code, 1001);

        sys_notes_mod::cleanup_test_file();
    }

    #[test]
    fn test_notes_persists_across_calls() {
        reset_notes_counter();
        let tmp = std::env::temp_dir();
        // 使用 "sys-" 前缀确保与 sys_notes_mod.rs 的测试文件不冲突
        let test_file = format!("{}/novakit-test-sys-persist.json", tmp.display());
        sys_notes_mod::set_test_file_path(std::path::PathBuf::from(&test_file));
        sys_notes_mod::cleanup_test_file();

        cmd_notes_create("持久化测试".to_string(), "body".to_string()).expect("创建成功");
        let list1 = cmd_notes_list().expect("list 1").notes;

        let list2 = cmd_notes_list().expect("list 2").notes;
        assert_eq!(list1.len(), list2.len());
        assert!(!list1.is_empty());

        sys_notes_mod::cleanup_test_file();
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
