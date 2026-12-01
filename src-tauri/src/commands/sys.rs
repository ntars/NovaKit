// SPDX-License-Identifier: Apache-2.0

//! sys 域命令：`sys_picker`（T-M4-05 取色）、`sys_capture`（T-M4-06 截图）。
//!
//! 屏幕取色与截屏天生属于系统 API：macOS 上是 `NSColorSampler` 与 `CGWindowListCreateImage`，
//! 走 `objc2`/`core-graphics` 属新增依赖，必须过 §7 审批，故这里**不假装能取色**——
//! `sys_picker` 只做颜色模型规范化（HEX/RGB/HSL 互转 + WCAG 对比度），取到的像素由前端
//! 或系统取色器传入。做不到的部分写在 `capability` 字段里，前端据此隐藏按钮。

use novakit_core::error::NkError;
use novakit_core::proc::runner::StdRunner;
use novakit_image::annotate::Annotation;
use novakit_image::capture::{self, CaptureResult};
use novakit_image::picker::{self, Color};
use serde::Serialize;
use serde_json::Value;
use std::path::PathBuf;

#[derive(Debug, Serialize)]
pub struct PickerResult {
    pub hex: String,
    pub rgb: RgbOut,
    pub hsl: HslOut,
    /// 与白底的 WCAG 对比度。
    pub contrast_on_white: f64,
    /// 与黑底的 WCAG 对比度。
    pub contrast_on_black: f64,
    /// 这套能力是怎么来的：`color-model` 表示只做了模型转换。
    pub capability: &'static str,
}

#[derive(Debug, Serialize)]
pub struct CaptureOut {
    pub path: String,
    pub bytes: usize,
    pub width: u32,
    pub height: u32,
    pub annotations: usize,
    /// 能力来源：`screencapture` = 调系统截屏工具。
    pub capability: &'static str,
}

/// `sys_capture`（T-M4-06）：抓一张屏，叠加矩形/箭头/文字/马赛克后落盘 png。
///
/// 契约只声明了 `{}`，参数全部可选：不给 `target` 就落到
/// `~/Pictures/NovaKit/shot-<毫秒>.png`；不给 `annotations` 就是裸截图。
///
/// 首次调用 macOS 会弹「屏幕录制」授权；没授权时 `screencapture` 退出码非 0，
/// 这里按 4001 报出来，不返回空图。
#[tauri::command]
pub fn sys_capture(
    target: Option<String>,
    annotations: Option<Value>,
) -> Result<CaptureOut, NkError> {
    let destination = resolve_target(target)?;
    let items: Vec<Annotation> = match annotations {
        None | Some(Value::Null) => Vec::new(),
        Some(value) => serde_json::from_value(value).map_err(|error| {
            novakit_image::invalid_input(format!("annotations 不是合法的标注数组：{error}"))
        })?,
    };
    let runner = StdRunner::default();
    let result: CaptureResult = capture::capture(&runner, &destination, &items)?;
    Ok(CaptureOut {
        path: result.path,
        bytes: result.bytes,
        width: result.width,
        height: result.height,
        annotations: result.annotations,
        capability: "screencapture",
    })
}

fn resolve_target(target: Option<String>) -> Result<PathBuf, NkError> {
    if let Some(path) = target {
        return Ok(PathBuf::from(path));
    }
    let home = std::env::var("HOME")
        .map_err(|_| novakit_image::invalid_input("拿不到 HOME，无法决定默认截图目录"))?;
    let dir = PathBuf::from(home).join("Pictures").join("NovaKit");
    std::fs::create_dir_all(&dir).map_err(|error| {
        novakit_image::invalid_input(format!("建目录 {} 失败：{error}", dir.display()))
    })?;
    Ok(dir.join(format!("shot-{}.png", now_millis())))
}

fn now_millis() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis())
}

#[derive(Debug, Serialize)]
pub struct RgbOut {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    /// CSS 形式的 `rgb(r, g, b)`。
    pub css: String,
}

#[derive(Debug, Serialize)]
pub struct HslOut {
    pub h: f64,
    pub s: f64,
    pub l: f64,
    /// CSS 形式的 `hsl(200, 50%, 40%)`。
    pub css: String,
}

#[tauri::command]
pub fn sys_picker(hex: Option<String>) -> Result<PickerResult, NkError> {
    let raw = hex.ok_or_else(|| {
        novakit_image::invalid_input(
            "缺少 hex：系统取色器取到的十六进制颜色需要由前端传入（屏幕取色依赖系统 API，见 openItems）",
        )
    })?;
    let color = picker::parse_hex(&raw)?;
    Ok(resolve(&color))
}

fn resolve(color: &Color) -> PickerResult {
    let white = picker::Color::from_rgb(255, 255, 255);
    let black = picker::Color::from_rgb(0, 0, 0);
    PickerResult {
        hex: color.hex.clone(),
        rgb: RgbOut {
            r: color.rgb.r,
            g: color.rgb.g,
            b: color.rgb.b,
            css: format!("rgb({}, {}, {})", color.rgb.r, color.rgb.g, color.rgb.b),
        },
        hsl: HslOut {
            h: color.hsl.h,
            s: color.hsl.s,
            l: color.hsl.l,
            css: format!("hsl({}, {}%, {}%)", color.hsl.h, color.hsl.s, color.hsl.l),
        },
        contrast_on_white: round2(color.contrast(&white)),
        contrast_on_black: round2(color.contrast(&black)),
        capability: "color-model",
    }
}

fn round2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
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
}
