// SPDX-License-Identifier: Apache-2.0

//! T-M5-07 sys.notes：便签待办，本地存储，无同步。

use super::NkError;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

const NOTES_FILE: &str = "notes.json";
static COUNTER: OnceLock<Mutex<u64>> = OnceLock::new();

pub fn get_counter() -> &'static Mutex<u64> {
    COUNTER.get_or_init(|| Mutex::new(1))
}

#[cfg(test)]
pub fn reset_notes_counter() {
    *get_counter().lock().unwrap() = 1;
}

thread_local! {
    static TEST_FILE_PATH: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// 获取便签文件路径（生产环境使用固定路径，测试环境通过 thread_local 覆盖）。
pub fn notes_path() -> Result<PathBuf, NkError> {
    let base = std::env::var("HOME").map_err(|_| NkError::new(1001).with_message("拿不到 HOME".to_string()))?;

    // 测试环境：使用 thread_local 存储的文件路径（每个测试线程独立）
    let path = TEST_FILE_PATH.with(|fp| fp.borrow().clone());
    if let Some(p) = path {
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent).map_err(|e| NkError::new(1001).with_message(format!("建目录 {} 失败：{e}", parent.display())))?;
        }
        return Ok(p);
    }

    // 生产环境：使用固定路径
    Ok(PathBuf::from(format!("{base}/Library/Application Support/NovaKit/{NOTES_FILE}")))
}

/// 设置测试文件路径（供测试调用，线程安全）。
#[cfg(test)]
pub fn set_test_file_path(path: PathBuf) {
    TEST_FILE_PATH.with(|fp| *fp.borrow_mut() = Some(path));
}

/// 清理测试文件路径（供测试调用，线程安全）。
#[cfg(test)]
pub fn clear_test_file_path() {
    TEST_FILE_PATH.with(|fp| *fp.borrow_mut() = None);
}

/// 便签条目。
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct NoteEntry {
    pub id: String,
    pub title: String,
    pub body: String,
    pub created_at: u64,
    pub updated_at: u64,
}

/// 内部辅助函数：读取所有便签（Tauri 命令委托调用）。
pub fn do_cmd_notes_list() -> Result<NotesResult, NkError> {
    let path = notes_path()?;
    if !path.exists() { return Ok(NotesResult { notes: Vec::new() }); }
    let content = std::fs::read_to_string(&path).map_err(|e| NkError::new(1001).with_message(format!("读取便签文件失败：{e}")))?;
    let notes: Vec<NoteEntry> = serde_json::from_str(&content).map_err(|e| NkError::new(1001).with_message(format!("便签文件格式错误：{e}")))?;
    Ok(NotesResult { notes })
}

/// 内部辅助函数：生成便签 ID（测试环境用 counter，生产环境从文件解析最大 ID）。
fn generate_next_id() -> Result<String, NkError> {
    let is_test = std::env::var("CARGO_CFG_TEST").is_ok();
    if is_test {
        let mut counter = get_counter().lock().unwrap();
        let current = *counter;
        *counter += 1;
        return Ok(format!("note-{current}"));
    }
    let file = notes_path().ok();
    match file {
        Some(p) if p.exists() => {
            let content = std::fs::read_to_string(&p).ok();
            if let Some(c) = content {
                let notes: Vec<NoteEntry> = serde_json::from_str(&c).ok().unwrap_or_default();
                let max_num = notes.iter()
                    .filter_map(|n| n.id.strip_prefix("note-"))
                    .filter_map(|s| s.parse::<u64>().ok())
                    .max().unwrap_or(0);
                return Ok(format!("note-{}", max_num + 1));
            }
        }
        _ => {}
    }
    let mut counter = get_counter().lock().unwrap();
    let current = *counter;
    *counter += 1;
    Ok(format!("note-{current}"))
}

/// 内部辅助函数：创建便签（Tauri 命令委托调用）。
pub fn do_cmd_notes_create(title: String, body: String) -> Result<NoteEntry, NkError> {
    if title.trim().is_empty() {
        return Err(NkError::new(1001).with_message("标题不能为空".to_string()));
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let id = generate_next_id()?;
    let note = NoteEntry {
        id: id.clone(), title, body, created_at: now, updated_at: now,
    };
    let mut notes = do_cmd_notes_list()?.notes;
    notes.push(note.clone());
    save_notes(&notes)?;
    Ok(note)
}

/// 内部辅助函数：删除便签（Tauri 命令委托调用）。
pub fn do_cmd_notes_delete(id: String) -> Result<NoteEntry, NkError> {
    let mut notes = do_cmd_notes_list()?.notes;
    let idx = notes.iter().position(|n| n.id == id);

    match idx {
        Some(i) => {
            let removed = notes.remove(i);
            save_notes(&notes)?;
            Ok(removed)
        }
        None => Err(NkError::new(1001).with_message(format!("便签 {id} 不存在"))),
    }
}

/// 内部辅助函数：导出便签（Tauri 命令委托调用）。
pub fn do_cmd_notes_export() -> Result<String, NkError> {
    let notes = do_cmd_notes_list()?.notes;
    serde_json::to_string_pretty(&notes).map_err(|e| NkError::new(1001).with_message(format!("序列化失败：{e}")))
}

fn save_notes(notes: &[NoteEntry]) -> Result<(), NkError> {
    let path = notes_path()?;
    let content = serde_json::to_string_pretty(notes).map_err(|e| NkError::new(1001).with_message(format!("序列化失败：{e}")))?;
    std::fs::write(&path, content).map_err(|e| NkError::new(1001).with_message(format!("写入便签文件失败：{e}")))?;
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
pub struct NotesResult {
    pub notes: Vec<NoteEntry>,
}

/// 清理当前测试线程的临时文件（供测试显式调用）。
#[cfg(test)]
pub fn cleanup_test_file() {
    TEST_FILE_PATH.with(|fp| {
        if let Some(path) = fp.borrow().as_ref() {
            let _ = std::fs::remove_file(path);
        }
    });
}

#[cfg(test)]
mod sys_tests {
    use super::*;

    #[test]
    fn test_notes_crud() {
        reset_notes_counter();
        let tmp = std::env::temp_dir();
        // 使用 "mod-" 前缀确保与 sys.rs 的测试文件不冲突
        let test_file = format!("{}/novakit-test-mod-crud.json", tmp.display());
        set_test_file_path(PathBuf::from(&test_file));
        cleanup_test_file();

        let note1 = do_cmd_notes_create("测试便签".to_string(), "这是内容".to_string()).expect("创建成功");
        assert!(note1.id.starts_with("note-"), "ID 格式应为 note-N");

        let list = do_cmd_notes_list().expect("list 成功").notes;
        assert_eq!(list.len(), 1);

        let exported = do_cmd_notes_export().expect("export 成功");
        assert!(exported.contains("测试便签"));

        let deleted = do_cmd_notes_delete(note1.id.clone()).expect("删除成功");
        assert_eq!(deleted.title, "测试便签");

        let err = do_cmd_notes_delete(note1.id).err().expect("重复删除应报错");
        assert_eq!(err.code, 1001);

        cleanup_test_file();
    }

    #[test]
    fn test_notes_rejects_empty_title() {
        reset_notes_counter();
        let tmp = std::env::temp_dir();
        // 使用 "mod-" 前缀确保与 sys.rs 的测试文件不冲突
        let test_file = format!("{}/novakit-test-mod-empty.json", tmp.display());
        set_test_file_path(PathBuf::from(&test_file));
        cleanup_test_file();

        let err = do_cmd_notes_create("  ".to_string(), "body".to_string()).err().expect("应报错");
        assert_eq!(err.code, 1001);

        cleanup_test_file();
    }

    #[test]
    fn test_notes_persists_across_calls() {
        reset_notes_counter();
        let tmp = std::env::temp_dir();
        // 使用 "mod-" 前缀确保与 sys.rs 的测试文件不冲突
        let test_file = format!("{}/novakit-test-mod-persist.json", tmp.display());
        set_test_file_path(PathBuf::from(&test_file));
        cleanup_test_file();

        do_cmd_notes_create("持久化测试".to_string(), "body".to_string()).expect("创建成功");
        let list1 = do_cmd_notes_list().expect("list 1").notes;

        let list2 = do_cmd_notes_list().expect("list 2").notes;
        assert_eq!(list1.len(), list2.len());
        assert!(!list1.is_empty());

        cleanup_test_file();
    }
}
