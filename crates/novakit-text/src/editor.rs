// SPDX-License-Identifier: Apache-2.0

//! `editor.rs`（T-M2-05）：纯文本文件的打开与原子保存。
//!
//! 读写全部经 `SafeFs`（R-NOVA-05），不碰 `std::fs`。
//! 打开上限来自 settings 的 `maxOpenFileMB`（默认 4MB）：超限由 `SafeFs::read_bytes`
//! 抛 `1004`——上限不许去掉（手册 T-M2-05）。

use novakit_core::fs::safe_fs::SafeFs;
use serde::Serialize;
use std::path::{Path, PathBuf};

use crate::Result;

/// 手册 T-M2-05 定的默认上限。
pub const DEFAULT_MAX_OPEN_FILE_MB: u32 = 4;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TextDocument {
    pub path: PathBuf,
    pub content: String,
    /// 内容字节数（UTF-8 编码后），前端显示用。
    pub bytes: u64,
}

/// 读一个文本文件；超过 `max_mb` 抛 `1004`，非 UTF-8 抛 `1001`。
pub fn open(fs: &dyn SafeFs, path: &Path, max_mb: u32) -> Result<TextDocument> {
    let limit = u64::from(max_mb.max(1)) * 1024 * 1024;
    let raw = fs.read_bytes(path, limit)?;
    let content = String::from_utf8(raw).map_err(|e| {
        crate::invalid_input(format!(
            "{} 不是 UTF-8 文本（第 {} 字节起非法）",
            path.display(),
            e.utf8_error().valid_up_to()
        ))
    })?;
    let bytes = content.len() as u64;
    Ok(TextDocument {
        path: path.to_path_buf(),
        content,
        bytes,
    })
}

/// 原子写回（`SafeFs::write_atomic` 走临时文件 + rename + fsync）。
pub fn save(fs: &dyn SafeFs, doc: &TextDocument, content: &str) -> Result<TextDocument> {
    fs.write_atomic(&doc.path, content.as_bytes())?;
    Ok(TextDocument {
        path: doc.path.clone(),
        content: content.to_string(),
        bytes: content.len() as u64,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use novakit_core::fs::safe_fs::RealFs;
    use std::fs;

    /// 每个用例独立临时目录：`max_read` 控制 SafeFs 的全局上限。
    fn sandbox(name: &str, bytes: &[u8], max_read: u64) -> (PathBuf, RealFs) {
        let dir =
            std::env::temp_dir().join(format!("novakit-editor-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("建临时目录");
        fs::write(dir.join("note.txt"), bytes).expect("写夹具");
        let fs = RealFs::new(dir.clone(), dir.join("tmp"), dir.join("trash"), max_read);
        (dir, fs)
    }

    #[test]
    fn test_open_reads_utf8_content() {
        let text = "第一行\n第二行\n";
        let (dir, fs) = sandbox("open", text.as_bytes(), 1024 * 1024);
        let doc = open(&fs, &dir.join("note.txt"), DEFAULT_MAX_OPEN_FILE_MB).expect("能打开");
        assert_eq!(doc.content, text);
        assert_eq!(doc.bytes, text.len() as u64);
        assert_eq!(doc.path, dir.join("note.txt"));
    }

    #[test]
    fn test_save_is_atomic_and_reloadable() {
        let (dir, fs) = sandbox("save", "旧内容\n".as_bytes(), 1024 * 1024);
        let path = dir.join("note.txt");
        let doc = open(&fs, &path, DEFAULT_MAX_OPEN_FILE_MB).expect("能打开");
        let saved = save(&fs, &doc, "新内容\n第二行\n").expect("能保存");
        assert_eq!(saved.bytes, "新内容\n第二行\n".len() as u64);

        let reloaded = open(&fs, &path, DEFAULT_MAX_OPEN_FILE_MB).expect("能再打开");
        assert_eq!(reloaded.content, "新内容\n第二行\n");

        let leftovers: Vec<String> = fs::read_dir(&dir)
            .expect("列目录")
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| name.starts_with(".novakit-write-"))
            .collect();
        assert!(
            leftovers.is_empty(),
            "临时文件必须清掉，残留：{leftovers:?}"
        );
    }

    #[test]
    fn test_over_limit_is_1004() {
        let (dir, fs) = sandbox("limit", &[b'a'; 32], 8);
        let err = open(&fs, &dir.join("note.txt"), DEFAULT_MAX_OPEN_FILE_MB).unwrap_err();
        assert_eq!(err.code, 1004);
        assert!(err.message.contains("超过上限"), "{}", err.message);
    }

    #[test]
    fn test_non_utf8_is_1001() {
        let (dir, fs) = sandbox("utf8", &[0xff, 0xfe, 0x41], 1024 * 1024);
        let err = open(&fs, &dir.join("note.txt"), DEFAULT_MAX_OPEN_FILE_MB).unwrap_err();
        assert_eq!(err.code, 1001);
        assert!(err.message.contains("不是 UTF-8"), "{}", err.message);
        assert!(err.message.contains("第 0 字节"), "{}", err.message);
    }
}
