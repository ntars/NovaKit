// SPDX-License-Identifier: Apache-2.0

//! 主窗口几何记忆（T-M1-03）：启动恢复、关闭写回 `settings.json` 的 `window` 键。
//!
//! 这里只做「Tauri 窗口 ↔ core 数据类型」的搬运；持久化与原子写在 `novakit-core::settings`。

use novakit_core::settings::{FileSettingsStore, SettingsStore, WindowGeom};
use tauri::{PhysicalPosition, PhysicalSize, WebviewWindow, Window};

/// 恢复上次的尺寸/位置；没有记录则什么都不做（沿用 `tauri.conf.json` 的 1280×800）。
pub fn restore(window: &WebviewWindow, store: &FileSettingsStore) {
    let Some(geom) = store.get().window else {
        return;
    };
    if geom.width == 0 || geom.height == 0 {
        return;
    }
    let _ = window.set_size(PhysicalSize::new(geom.width, geom.height));
    if geom.maximized {
        let _ = window.maximize();
    } else {
        let _ = window.set_position(PhysicalPosition::new(geom.x, geom.y));
    }
}

/// 关闭前写回当前几何；失败不阻塞退出（配置坏了不该让程序关不掉）。
pub fn remember(window: &Window, store: &FileSettingsStore) {
    let maximized = window.is_maximized().unwrap_or(false);
    let (Ok(size), Ok(position)) = (window.inner_size(), window.outer_position()) else {
        return;
    };
    let geom = WindowGeom {
        width: size.width,
        height: size.height,
        x: position.x,
        y: position.y,
        maximized,
        extra: serde_json::Map::new(),
    };
    let _ = store.patch(&mut |settings| settings.window = Some(geom.clone()));
}
