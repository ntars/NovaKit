// SPDX-License-Identifier: Apache-2.0

mod commands;
mod window;

use novakit_core::fs::safe_fs::RealFs;
use novakit_core::settings::FileSettingsStore;
use std::sync::Arc;
use tauri::Manager;

// 命令模块短别名（压缩 generate_handler! 调用长度）。
use commands::{about, clipboard, components, diag, dev_calc, dev_http, dev_password};
use commands::{file, image, job, media, pdf, ping, settings, sys, text};
use commands::{text_color, text_qr, text_textkit, text_timestamp, tool};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    build_builder().run(tauri::generate_context!()).expect("error building app");
}

/// 构建 Tauri Builder（命令注册 + setup + 窗口事件）。
fn build_builder() -> tauri::Builder<tauri::Wry> {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            ping::cmd_sys_ping, text::cmd_text_json, text::cmd_text_codec, text::cmd_text_regex,
            text::cmd_text_editor, text::cmd_text_markdown, text_textkit::cmd_text_textkit,
            text_timestamp::cmd_text_timestamp, text_qr::cmd_text_qr, text_color::cmd_text_color,
            file::cmd_file_hash, file::cmd_file_dupes, file::cmd_file_rename,
            file::cmd_file_search, file::cmd_file_split, file::cmd_file_merge,
            file::cmd_file_disk, file::cmd_file_diff, file::cmd_file_fixname,
            file::cmd_file_archive, file::cmd_file_preview,
            image::cmd_image_convert, image::cmd_image_compress,
            image::cmd_image_view, image::cmd_image_batch,
            sys::cmd_sys_picker, sys::cmd_sys_capture, sys::cmd_sys_info,
            sys::cmd_process_list, sys::cmd_process_kill,
            sys::cmd_notes_list, sys::cmd_notes_create,
            sys::cmd_notes_delete, sys::cmd_notes_export,
            pdf::cmd_pdf_view,
            clipboard::cmd_clipboard_history, clipboard::cmd_clipboard_set,
            clipboard::cmd_clipboard_clear,
            media::cmd_media_player, media::cmd_media_transcode, media::cmd_media_info,
            tool::cmd_tool_run, job::cmd_job_start, job::cmd_job_cancel,
            settings::cmd_settings_get, settings::cmd_settings_set,
            about::cmd_sys_about, components::cmd_components_list,
            diag::cmd_diag_export, dev_http::cmd_dev_http,
            dev_calc::cmd_dev_calc, dev_password::cmd_dev_password,
        ])
        .setup(setup_app)
        .on_window_event(|window, event| {
            if matches!(event, tauri::WindowEvent::CloseRequested { .. }) {
                let store = window.state::<Arc<FileSettingsStore>>();
                window::remember(window, store.inner());
            }
        })
}

/// 启动期装配：配置存储、文件闸门、确认闸门、窗口恢复。
fn setup_app(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    enable_logging(app);
    let dir = app.path().app_config_dir()?;
    let (store, _outcome) = FileSettingsStore::open(dir)?;
    let store = Arc::new(store);
    app.manage(Arc::clone(&store));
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
    Ok(RealFs::new(app.path().home_dir()?, cache.join("tmp"), cache.join("trash"), 64 * 1024 * 1024))
}

/// debug 构建挂日志插件；装上失败只打印，不影响启动。
fn enable_logging(app: &mut tauri::App) {
    if !cfg!(debug_assertions) { return; }
    let plugin = tauri_plugin_log::Builder::default().level(log::LevelFilter::Info).build();
    if let Err(err) = app.handle().plugin(plugin) { eprintln!("日志插件未装上：{err}"); }
}
