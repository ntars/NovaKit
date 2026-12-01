// SPDX-License-Identifier: Apache-2.0

//! `picker.rs`（T-M4-05）：取色的颜色模型层——HEX / RGB / HSL 三套表示互转。
//!
//! 屏幕取色本身要调系统 API（macOS 是 `NSColorSampler`），属新增依赖，需走 §7 审批；
//! 这一层只保证「同一种颜色在三套表示之间来回转不漂移」，前端取到像素后交给这里规范化。

use crate::Result;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

/// 色相 0…360、饱和度与亮度 0…100（保留两位小数）。
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Hsl {
    pub h: f64,
    pub s: f64,
    pub l: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Color {
    pub hex: String,
    pub rgb: Rgb,
    pub hsl: Hsl,
}

impl Color {
    #[must_use]
    pub fn from_rgb(r: u8, g: u8, b: u8) -> Self {
        let rgb = Rgb { r, g, b };
        Self {
            hex: format!("#{r:02x}{g:02x}{b:02x}"),
            rgb,
            hsl: rgb_to_hsl(rgb),
        }
    }

    /// 与另一种颜色的对比度（WCAG 相对亮度比，1…21）。
    #[must_use]
    pub fn contrast(&self, other: &Self) -> f64 {
        let (first, second) = (luminance(self.rgb), luminance(other.rgb));
        let (bright, dark) = if first >= second {
            (first, second)
        } else {
            (second, first)
        };
        (bright + 0.05) / (dark + 0.05)
    }
}

/// 解析 `#RRGGBB` / `RRGGBB` / `#RGB` / `RGB`，大小写不敏感。
pub fn parse_hex(input: &str) -> Result<Color> {
    let trimmed = input.trim();
    let body = trimmed.strip_prefix('#').unwrap_or(trimmed);
    let expanded = match body.len() {
        3 => {
            let mut out = String::with_capacity(6);
            for ch in body.chars() {
                out.push(ch);
                out.push(ch);
            }
            out
        }
        6 => body.to_string(),
        other => {
            return Err(crate::invalid_input(format!(
                "十六进制颜色必须是 3 位或 6 位，收到 {other} 位：{input}"
            )));
        }
    };

    let channel = |start: usize| -> Result<u8> {
        let slice = expanded
            .get(start..start + 2)
            .ok_or_else(|| crate::invalid_input(format!("十六进制颜色缺少通道：{input}")))?;
        u8::from_str_radix(slice, 16).map_err(|error| {
            crate::invalid_input(format!("非法十六进制颜色 {input}（{slice}）：{error}"))
        })
    };
    Ok(Color::from_rgb(channel(0)?, channel(2)?, channel(4)?))
}

#[must_use]
pub fn rgb_to_hsl(rgb: Rgb) -> Hsl {
    let r = f64::from(rgb.r) / 255.0;
    let g = f64::from(rgb.g) / 255.0;
    let b = f64::from(rgb.b) / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    let l = (max + min) / 2.0;

    if delta.abs() < f64::EPSILON {
        return Hsl {
            h: 0.0,
            s: 0.0,
            l: round2(l * 100.0),
        };
    }

    let s = if l > 0.5 {
        delta / (2.0 - max - min)
    } else {
        delta / (max + min)
    };
    let h = if (max - r).abs() < f64::EPSILON {
        60.0 * ((g - b) / delta)
    } else if (max - g).abs() < f64::EPSILON {
        60.0 * (2.0 + (b - r) / delta)
    } else {
        60.0 * (4.0 + (r - g) / delta)
    };
    let h = if h < 0.0 { h + 360.0 } else { h };
    Hsl {
        h: round2(h),
        s: round2(s * 100.0),
        l: round2(l * 100.0),
    }
}

#[must_use]
pub fn hsl_to_rgb(hsl: Hsl) -> Rgb {
    let h = hsl.h.rem_euclid(360.0);
    let s = (hsl.s / 100.0).clamp(0.0, 1.0);
    let l = (hsl.l / 100.0).clamp(0.0, 1.0);
    if s <= f64::EPSILON {
        let value = to_channel(l);
        return Rgb {
            r: value,
            g: value,
            b: value,
        };
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    Rgb {
        r: to_channel(hue_to_rgb(p, q, h + 120.0)),
        g: to_channel(hue_to_rgb(p, q, h)),
        b: to_channel(hue_to_rgb(p, q, h - 120.0)),
    }
}

fn hue_to_rgb(p: f64, q: f64, t: f64) -> f64 {
    let t = if t < 0.0 {
        t + 360.0
    } else if t > 360.0 {
        t - 360.0
    } else {
        t
    };
    if t < 60.0 {
        p + (q - p) * t / 60.0
    } else if t < 180.0 {
        q
    } else if t < 240.0 {
        p + (q - p) * (240.0 - t) / 60.0
    } else {
        p
    }
}

fn to_channel(value: f64) -> u8 {
    let scaled = (value * 255.0).round();
    if scaled <= 0.0 {
        return 0;
    }
    if scaled >= 255.0 {
        return 255;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    {
        scaled as u8
    }
}

fn round2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

/// WCAG 相对亮度。
fn luminance(rgb: Rgb) -> f64 {
    let channel = |value: u8| -> f64 {
        let normalized = f64::from(value) / 255.0;
        if normalized <= 0.039_28 {
            normalized / 12.92
        } else {
            ((normalized + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(rgb.r) + 0.7152 * channel(rgb.g) + 0.0722 * channel(rgb.b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hex_roundtrip_and_shortform() {
        let color = parse_hex("#1e90ff").expect("六位");
        assert_eq!(
            color.rgb,
            Rgb {
                r: 30,
                g: 144,
                b: 255
            }
        );
        assert_eq!(color.hex, "#1e90ff");

        let short = parse_hex("#f80").expect("三位");
        assert_eq!(
            short.rgb,
            Rgb {
                r: 255,
                g: 136,
                b: 0
            }
        );
        assert_eq!(short.hex, "#ff8800");

        assert_eq!(parse_hex("00FF00").expect("无井号").hex, "#00ff00");
        assert_eq!(
            parse_hex("  #AbCdEf ").expect("大小写与空格").hex,
            "#abcdef"
        );
        assert_eq!(
            parse_hex("#123456").expect("往返").rgb,
            Rgb {
                r: 0x12,
                g: 0x34,
                b: 0x56
            }
        );
    }

    #[test]
    fn test_invalid_hex_is_1001() {
        for bad in ["", "#", "#12", "#12345", "#zzzzzz", "#1234567"] {
            let error = parse_hex(bad).unwrap_err();
            assert_eq!(error.code, 1001, "{bad}");
            assert!(
                error.message.contains("十六进制"),
                "{bad}: {}",
                error.message
            );
        }
    }

    #[test]
    fn test_rgb_to_hsl_known_vectors() {
        let red = rgb_to_hsl(Rgb { r: 255, g: 0, b: 0 });
        assert_eq!(
            red,
            Hsl {
                h: 0.0,
                s: 100.0,
                l: 50.0
            }
        );

        let green = rgb_to_hsl(Rgb { r: 0, g: 255, b: 0 });
        assert_eq!(
            green,
            Hsl {
                h: 120.0,
                s: 100.0,
                l: 50.0
            }
        );

        let blue = rgb_to_hsl(Rgb { r: 0, g: 0, b: 255 });
        assert_eq!(
            blue,
            Hsl {
                h: 240.0,
                s: 100.0,
                l: 50.0
            }
        );

        let gray = rgb_to_hsl(Rgb {
            r: 128,
            g: 128,
            b: 128,
        });
        assert_eq!(gray.s, 0.0);
        assert!((gray.l - 50.196).abs() < 0.01, "{gray:?}");

        let white = rgb_to_hsl(Rgb {
            r: 255,
            g: 255,
            b: 255,
        });
        assert_eq!((white.h, white.s, white.l), (0.0, 0.0, 100.0));
        let black = rgb_to_hsl(Rgb { r: 0, g: 0, b: 0 });
        assert_eq!((black.h, black.s, black.l), (0.0, 0.0, 0.0));
    }

    #[test]
    fn test_hsl_to_rgb_reverses_every_channel_exactly() {
        for hex in [
            "#000000", "#ffffff", "#1e90ff", "#ff8800", "#12ab34", "#deadbe", "#808080", "#0a0b0c",
        ] {
            let color = parse_hex(hex).expect("合法");
            let back = hsl_to_rgb(color.hsl);
            assert_eq!(
                back, color.rgb,
                "{hex} 经 HSL 往返后漂移：{:?} → {:?} → {:?}",
                color.rgb, color.hsl, back
            );
        }
    }

    #[test]
    fn test_hue_wraps_and_gray_ignores_hue() {
        let wrapped = hsl_to_rgb(Hsl {
            h: 480.0,
            s: 100.0,
            l: 50.0,
        });
        assert_eq!(wrapped, Rgb { r: 0, g: 255, b: 0 }, "480° 等价于 120°");

        let gray = hsl_to_rgb(Hsl {
            h: 200.0,
            s: 0.0,
            l: 50.0,
        });
        assert_eq!(
            gray,
            Rgb {
                r: 128,
                g: 128,
                b: 128
            },
            "饱和度 0 时色相无意义"
        );
    }

    #[test]
    fn test_contrast_matches_wcag_reference() {
        let black = Color::from_rgb(0, 0, 0);
        let white = Color::from_rgb(255, 255, 255);
        assert!(
            (black.contrast(&white) - 21.0).abs() < 0.01,
            "黑白对比度应为 21:1"
        );
        assert!(
            (black.contrast(&black) - 1.0).abs() < 0.001,
            "同色对比度应为 1:1"
        );
    }
}
