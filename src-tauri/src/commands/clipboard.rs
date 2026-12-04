// SPDX-License-Identifier: Apache-2.0

//! clipboard 域命令：`cmd_clipboard_history` / `cmd_clipboard_set` / `cmd_clipboard_clear`（T-M4-08）。
//!
//! 历史落盘到 `app_data_dir()/clipboard-history.json`，字节读写走文件闸门（`SafeFs`）。
//! 上限取设置里的 `limits.clipboardItems`（默认 200，范围 0..1000），钉住的条目永不被上限挤出。

use novakit_clipboard::history::{self, ClipEntry, ClipStore};
use novakit_clipboard::system;
use novakit_core::error::NkError;
use novakit_core::fs::safe_fs::{RealFs, SafeFs};
use novakit_core::proc::runner::StdRunner;
use novakit_core::settings::FileSettingsStore;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::{Manager, State};

/// 三条剪贴板命令的统一返回。
#[derive(Debug, Serialize)]
pub struct ClipboardResult {
    pub items: Vec<ClipEntry>,
    pub total: usize,
    pub pinned: usize,
    pub limit: u32,
    pub store: String,
    /// 能力来源：`pbcopy` = 系统剪贴板过滤器。
    pub capability: &'static str,
}

/// `cmd_clipboard_history {}`：先把当前系统剪贴板收进历史，再回整份列表。
#[tauri::command]
pub fn cmd_clipboard_history(
    fs: State<'_, Arc<RealFs>>,
    settings: State<'_, Arc<FileSettingsStore>>,
    app: tauri::AppHandle,
) -> Result<ClipboardResult, NkError> {
    let path = store_path(&app)?;
    let limit = limit_of(settings.inner().as_ref());
    let mut store = history::load(gate(&fs), &path)?;

    // 采集当前剪贴板：读不到不算致命（历史依然可看），只是这一条不进库。
    let runner = StdRunner::default();
    if let Ok(text) = system::read_text(&runner)
        && !text.trim().is_empty()
    {
        history::push(&mut store, &text, limit, now_millis())?;
        history::save(gate(&fs), &path, &store)?;
    }
    Ok(report(store, limit, &path))
}

/// `cmd_clipboard_set {text}`：写系统剪贴板，同时记进历史。
#[tauri::command]
pub fn cmd_clipboard_set(
    fs: State<'_, Arc<RealFs>>,
    settings: State<'_, Arc<FileSettingsStore>>,
    app: tauri::AppHandle,
    text: String,
) -> Result<ClipboardResult, NkError> {
    let path = store_path(&app)?;
    let limit = limit_of(settings.inner().as_ref());
    let runner = StdRunner::default();
    system::write_text(&runner, &text)?;

    let mut store = history::load(gate(&fs), &path)?;
    history::push(&mut store, &text, limit, now_millis())?;
    history::save(gate(&fs), &path, &store)?;
    Ok(report(store, limit, &path))
}

/// `cmd_clipboard_clear { keepPinned: false }`：清掉所有条目（含钉住）。
/// `cmd_clipboard_clear { keepPinned: true }` 或省略：清掉未钉住的条目，钉住的原样保留。
#[tauri::command]
pub fn cmd_clipboard_clear(
    fs: State<'_, Arc<RealFs>>,
    settings: State<'_, Arc<FileSettingsStore>>,
    app: tauri::AppHandle,
    keep_pinned: Option<bool>,
) -> Result<ClipboardResult, NkError> {
    let path = store_path(&app)?;
    let limit = limit_of(settings.inner().as_ref());
    let mut store = history::load(gate(&fs), &path)?;
    let keep_pinned = keep_pinned.unwrap_or(true);
    history::clear(&mut store, keep_pinned);
    history::save(gate(&fs), &path, &store)?;
    Ok(report(store, limit, &path))
}

/// 把 `State` 里的闸门取成 trait 对象。
fn gate<'r>(fs: &State<'r, Arc<RealFs>>) -> &'r dyn SafeFs {
    fs.inner().as_ref()
}

/// 历史上限：设置里的 `clipboardItems`，越界夹到 0..=1000。
fn limit_of(settings: &FileSettingsStore) -> u32 {
    use novakit_core::settings::SettingsStore;
    settings
        .get()
        .limits
        .clipboard_items
        .min(history::MAX_LIMIT)
}

/// 历史文件路径：`app_data_dir()/clipboard-history.json`，目录不存在就建。
fn store_path(app: &tauri::AppHandle) -> Result<PathBuf, NkError> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|error| NkError::new(4001).with_message(format!("拿不到应用数据目录：{error}")))?;
    std::fs::create_dir_all(&dir).map_err(|error| {
        NkError::new(4001).with_message(format!("建目录 {} 失败：{error}", dir.display()))
    })?;
    Ok(dir.join(history::STORE_FILE))
}

fn report(store: ClipStore, limit: u32, path: &Path) -> ClipboardResult {
    let total = store.items.len();
    let pinned = store.items.iter().filter(|item| item.pinned).count();
    ClipboardResult {
        items: history::entries(&store),
        total,
        pinned,
        limit,
        store: path.display().to_string(),
        capability: "pbcopy",
    }
}

fn now_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis() as u64)
}
