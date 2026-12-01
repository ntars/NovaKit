// SPDX-License-Identifier: Apache-2.0

//! 剪贴板历史的存储与检索（T-M4-08）。
//!
//! 三条硬规则：
//! 1. **上限来自设置里的 `clipboardItems`**，不是写死常量；`0` 表示不保留未钉住的条目。
//! 2. **钉住（pinned）的条目永不被上限挤出**——用户显式钉的就是要留。
//! 3. **落盘走文件闸门**（`SafeFs`），磁盘上没有文件就是空历史，不报错、不凭空造。

use std::path::Path;

use novakit_core::fs::safe_fs::SafeFs;
use serde::{Deserialize, Serialize};

use crate::{Result, invalid_input};

/// 存储格式版本，改结构时递增。
pub const STORE_VERSION: u32 = 1;
/// 单条文本上限（1 MiB）：再大就不是「剪贴板历史」而是数据搬运了。
pub const MAX_TEXT_BYTES: usize = 1024 * 1024;
/// 列表预览截断长度。
pub const MAX_PREVIEW_CHARS: usize = 120;
/// `clipboardItems` 的合法区间（与 `contracts/settings.schema.json` 对齐）。
pub const MAX_LIMIT: u32 = 1000;
/// 默认文件名。
pub const STORE_FILE: &str = "clipboard-history.json";

/// 一条历史。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClipItem {
    /// 内容哈希（FNV-1a 64），同文本同 id，天然去重。
    pub id: String,
    pub text: String,
    pub pinned: bool,
    /// Unix 毫秒。
    pub created_at: u64,
    /// 同一文本被复制过几次。
    pub hits: u32,
}

/// 对外展示的一条（带预览）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ClipEntry {
    pub id: String,
    pub text: String,
    pub preview: String,
    pub pinned: bool,
    pub created_at: u64,
    pub hits: u32,
}

/// 整份历史。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClipStore {
    pub version: u32,
    pub items: Vec<ClipItem>,
}

impl Default for ClipStore {
    fn default() -> Self {
        Self {
            version: STORE_VERSION,
            items: Vec::new(),
        }
    }
}

/// 从磁盘读历史；没有文件就是空历史。
pub fn load(fs: &dyn SafeFs, path: &Path) -> Result<ClipStore> {
    if !fs.exists(path)? {
        return Ok(ClipStore::default());
    }
    let bytes = fs.read_bytes(path, (MAX_TEXT_BYTES as u64) * 16)?;
    let mut store: ClipStore = serde_json::from_slice(&bytes).map_err(|error| {
        invalid_input(format!("剪贴板历史文件损坏（{}）：{error}", path.display()))
    })?;
    store.version = STORE_VERSION;
    Ok(store)
}

/// 原子写回历史。
pub fn save(fs: &dyn SafeFs, path: &Path, store: &ClipStore) -> Result<()> {
    let bytes = serde_json::to_vec_pretty(store)
        .map_err(|error| invalid_input(format!("序列化历史失败：{error}")))?;
    fs.write_atomic(path, &bytes)
}

/// 记一条新复制；同文本只前移 + `hits` 自增，不产生重复行。
pub fn push(store: &mut ClipStore, text: &str, limit: u32, now: u64) -> Result<ClipItem> {
    validate_text(text)?;
    let id = digest(text);
    if let Some(index) = store.items.iter().position(|item| item.id == id) {
        let mut item = store.items.remove(index);
        item.created_at = now;
        item.hits = item.hits.saturating_add(1);
        store.items.insert(0, item.clone());
        prune(store, limit);
        return Ok(item);
    }
    let item = ClipItem {
        id,
        text: text.to_string(),
        pinned: false,
        created_at: now,
        hits: 1,
    };
    store.items.insert(0, item.clone());
    prune(store, limit);
    Ok(item)
}

/// 按上限裁剪：钉住的全部保留，剩下的名额给最近的未钉住条目。
pub fn prune(store: &mut ClipStore, limit: u32) -> usize {
    let limit = limit.min(MAX_LIMIT) as usize;
    let mut kept_unpinned = 0usize;
    let mut removed = 0usize;
    store.items.retain(|item| {
        if item.pinned {
            return true;
        }
        if kept_unpinned < limit {
            kept_unpinned += 1;
            true
        } else {
            removed += 1;
            false
        }
    });
    removed
}

/// 大小写不敏感的子串搜索；空查询返回全部。排序：钉住优先，其余按时间倒序。
pub fn search(store: &ClipStore, query: &str) -> Vec<ClipEntry> {
    let needle = query.trim().to_lowercase();
    let mut hits: Vec<&ClipItem> = store
        .items
        .iter()
        .filter(|item| needle.is_empty() || item.text.to_lowercase().contains(&needle))
        .collect();
    hits.sort_by(|left, right| {
        right
            .pinned
            .cmp(&left.pinned)
            .then(right.created_at.cmp(&left.created_at))
    });
    hits.into_iter().map(entry_of).collect()
}

/// 钉住 / 取消钉住。
pub fn set_pinned(store: &mut ClipStore, id: &str, pinned: bool) -> Result<ClipItem> {
    let item = store
        .items
        .iter_mut()
        .find(|item| item.id == id)
        .ok_or_else(|| invalid_input(format!("剪贴板历史里没有 id={id} 的条目")))?;
    item.pinned = pinned;
    Ok(item.clone())
}

/// 清空。`keep_pinned=false` 时连钉住的一起清。返回清掉的条数。
pub fn clear(store: &mut ClipStore, keep_pinned: bool) -> usize {
    let before = store.items.len();
    if keep_pinned {
        store.items.retain(|item| item.pinned);
    } else {
        store.items.clear();
    }
    before - store.items.len()
}

/// 全部条目（带预览）。
pub fn entries(store: &ClipStore) -> Vec<ClipEntry> {
    store.items.iter().map(entry_of).collect()
}

fn entry_of(item: &ClipItem) -> ClipEntry {
    ClipEntry {
        id: item.id.clone(),
        text: item.text.clone(),
        preview: preview(&item.text),
        pinned: item.pinned,
        created_at: item.created_at,
        hits: item.hits,
    }
}

/// 预览：压掉换行、按字符截断（不按字节切，免得切坏 UTF-8）。
pub fn preview(text: &str) -> String {
    let flat = text.replace(['\r', '\n', '\t'], " ");
    let trimmed = flat.trim();
    let mut out: String = trimmed.chars().take(MAX_PREVIEW_CHARS).collect();
    if trimmed.chars().count() > MAX_PREVIEW_CHARS {
        out.push('…');
    }
    out
}

/// 文本合法性：非空白、不超上限。
fn validate_text(text: &str) -> Result<()> {
    if text.trim().is_empty() {
        return Err(invalid_input("剪贴板文本为空"));
    }
    if text.len() > MAX_TEXT_BYTES {
        return Err(invalid_input(format!(
            "剪贴板文本 {} 字节，超过单条上限 {} 字节",
            text.len(),
            MAX_TEXT_BYTES
        )));
    }
    Ok(())
}

/// FNV-1a 64 位：零依赖、跨进程稳定，用来做去重 id。
fn digest(text: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

#[cfg(test)]
#[path = "history_tests.rs"]
mod tests;
