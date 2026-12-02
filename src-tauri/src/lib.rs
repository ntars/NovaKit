// SPDX-License-Identifier: Apache-2.0

mod commands;
mod window;

use novakit_core::fs::safe_fs::RealFs;
use novakit_core::settings::FileSettingsStore;
use std::sync::Arc;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            commands::ping::cmd_ping,
            commands::text::text_json,
            commands::text::text_codec,
            commands::text::text_regex,
            commands::text::text_editor,
            commands::text::text_markdown,
            commands::file::cmd_file_hash,
            commands::file::cmd_file_dupes,
            commands::file::cmd_file_rename,
            commands::file::cmd_file_search,
            commands::file::cmd_file_split,
            commands::file::cmd_file_merge,
            commands::file::cmd_file_disk,
            commands::file::cmd_file_diff,
            commands::file::cmd_file_fixname,
            commands::file::cmd_file_archive,
            commands::file::cmd_file_preview,
            commands::image::cmd_image_convert,
            commands::image::cmd_image_compress,
            commands::image::cmd_image_view,
            commands::image::cmd_image_batch,
            commands::sys::sys_picker,
            commands::sys::sys_capture,
            commands::sys::cmd_sysinfo,
            commands::sys::cmd_process_list,
            commands::sys::cmd_process_kill,
            commands::sys::cmd_notes_list,
            commands::sys::cmd_notes_create,
            commands::sys::cmd_notes_delete,
            commands::sys::cmd_notes_export,
            commands::pdf::pdf_view,
            commands::clipboard::cmd_clipboard_history,
            commands::clipboard::cmd_clipboard_set,
            commands::clipboard::cmd_clipboard_clear,
            commands::media::media_player,
            commands::media::media_transcode,
            commands::media::media_info
        ])
        .setup(setup_app)
        .on_window_event(|window, event| {
            if matches!(event, tauri::WindowEvent::CloseRequested { .. }) {
                let store = window.state::<Arc<FileSettingsStore>>();
                window::remember(window, store.inner());
            }
        })
        .run(tauri::generate_context!())
        .expect("error while building tauri application");
}

/// 启动期装配：配置存储、文件闸门、确认闸门、窗口恢复。
fn setup_app(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    enable_logging(app);

    // 唯一配置源：app_config_dir()/settings.json（手册 5.1）
    let dir = app.path().app_config_dir()?;
    let (store, _outcome) = FileSettingsStore::open(dir)?;
    let store = Arc::new(store);
    app.manage(Arc::clone(&store));

    // 唯一文件闸门：所有读写经此实例（R-NOVA-05 / R-NOVA-21）
    let fs = Arc::new(open_fs(app)?);
    app.manage(Arc::clone(&fs));
    app.manage(Arc::new(novakit_core::confirm::ConfirmGate::new()));

    if let Some(main) = app.get_webview_window("main") {
        window::restore(&main, &store);
    }
    Ok(())
}

fn open_fs(app: &tauri::App) -> Result<RealFs, Box<dyn std::error::Error>> {
    let cache = app.path().app_cache_dir()?;
    Ok(RealFs::new(
        app.path().home_dir()?,
        cache.join("tmp"),
        cache.join("trash"),
        64 * 1024 * 1024,
    ))
}

/// debug 构建挂日志插件；装上失败只打印，不影响启动。
fn enable_logging(app: &mut tauri::App) {
    if !cfg!(debug_assertions) {
        return;
    }
    let plugin = tauri_plugin_log::Builder::default()
        .level(log::LevelFilter::Info)
        .build();
    if let Err(err) = app.handle().plugin(plugin) {
        eprintln!("日志插件未装上：{err}");
    }
}
