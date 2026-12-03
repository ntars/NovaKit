// SPDX-License-Identifier: Apache-2.0

//! T-M4-05 sys_picker：颜色模型规范化（HEX/RGB/HSL 互转 + WCAG 对比度）。

use super::NkError;
use super::round2;
use novakit_image::picker::{self, Color};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize)]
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

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RgbOut {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub css: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct HslOut {
    pub h: f64,
    pub s: f64,
    pub l: f64,
    pub css: String,
}

pub fn resolve(color: &Color) -> PickerResult {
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

/// Tauri 命令入口：从可选字符串解析颜色并返回规范化结果。
pub fn do_sys_picker(color: Option<String>) -> Result<PickerResult, NkError> {
    let color = match color {
        Some(c) => picker::parse_hex(&c).map_err(|e| NkError::new(e.code).with_message(e.message))?,
        None => return Err(NkError::new(1001).with_message("系统取色器不可用".to_string())),
    };
    Ok(resolve(&color))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_picker_normalizes_all_three_notations() {
        let result = do_sys_picker(Some("#1E90FF".to_string())).expect("合法");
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
        let error = do_sys_picker(None).unwrap_err();
        assert_eq!(error.code, 1001);
        assert!(error.message.contains("系统取色器"), "{}", error.message);
        assert_eq!(do_sys_picker(Some("nope".to_string())).unwrap_err().code, 1001);
    }

    #[test]
    fn test_picker_shortform_hex() {
        let result = do_sys_picker(Some("#f80".to_string())).expect("合法");
        assert_eq!(result.hex, "#ff8800");
    }

    #[test]
    fn test_picker_uppercase_normalized() {
        let result = do_sys_picker(Some("#FF0000".to_string())).expect("合法");
        assert_eq!(result.hex, "#ff0000");
    }

    #[test]
    fn test_picker_no_hash() {
        let result = do_sys_picker(Some("1E90FF".to_string())).expect("合法");
        assert_eq!(result.hex, "#1e90ff");
    }

    #[test]
    fn test_picker_invalid_hex() {
        assert_eq!(do_sys_picker(Some("#zzz".to_string())).unwrap_err().code, 1001);
        assert_eq!(do_sys_picker(Some("#12".to_string())).unwrap_err().code, 1001);
        assert_eq!(do_sys_picker(Some("#1234567".to_string())).unwrap_err().code, 1001);
    }
}
