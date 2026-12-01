// SPDX-License-Identifier: Apache-2.0

//! `annotate.rs`：截图标注（矩形 / 箭头 / 文字 / 马赛克）。
//!
//! 全部手写光栅化，不引绘图库：标注只需要直线、方框、点阵文字和分块平均，
//! 引一个 2D 引擎（tiny-skia 之类）得走 §7 审批，收益不值。
//!
//! 两条硬规矩：
//! 1. 任何越界坐标都裁剪到图内，绝不 panic；
//! 2. 参数非法（线宽 0、文字超长、块大小 0）一律 1001，不静默画成别的东西。

use image::RgbaImage;
use serde::{Deserialize, Serialize};

use crate::draw;
use crate::{NkError, invalid_input};

/// 最小线宽（像素）。
pub const MIN_THICKNESS: u32 = 1;
/// 最大线宽（像素）。
pub const MAX_THICKNESS: u32 = 32;
/// 单条文字标注的字符上限。
pub const MAX_TEXT_CHARS: usize = 256;
/// 文字放大倍率上限。
pub const MAX_SCALE: u32 = 16;
/// 马赛克块大小上限（像素）。
pub const MAX_MOSAIC_BLOCK: u32 = 256;

const DEFAULT_COLOR: [u8; 4] = [255, 59, 48, 255];

/// 一个标注图元。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Annotation {
    /// 空心矩形边框。
    Rect {
        x: i32,
        y: i32,
        width: u32,
        height: u32,
        #[serde(default = "default_color")]
        color: [u8; 4],
        #[serde(default = "default_thickness")]
        thickness: u32,
    },
    /// 从 `from` 指向 `to` 的箭头（末端带箭头）。
    Arrow {
        from: [i32; 2],
        to: [i32; 2],
        #[serde(default = "default_color")]
        color: [u8; 4],
        #[serde(default = "default_thickness")]
        thickness: u32,
    },
    /// 点阵文字（5×7，支持数字、A-Z 与少量标点，小写自动转大写）。
    Text {
        x: i32,
        y: i32,
        text: String,
        #[serde(default = "default_color")]
        color: [u8; 4],
        #[serde(default = "default_scale")]
        scale: u32,
    },
    /// 区域马赛克（按块取平均色填充，用于遮挡敏感信息）。
    Mosaic {
        x: i32,
        y: i32,
        width: u32,
        height: u32,
        #[serde(default = "default_block")]
        block: u32,
    },
}

fn default_color() -> [u8; 4] {
    DEFAULT_COLOR
}

fn default_thickness() -> u32 {
    2
}

fn default_scale() -> u32 {
    2
}

fn default_block() -> u32 {
    12
}

impl Annotation {
    /// 图元名，回给前端做进度/日志。
    #[must_use]
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Rect { .. } => "rect",
            Self::Arrow { .. } => "arrow",
            Self::Text { .. } => "text",
            Self::Mosaic { .. } => "mosaic",
        }
    }

    /// 参数自检，非法即 1001。
    fn validate(&self) -> Result<(), NkError> {
        match self {
            Self::Rect { thickness, .. } | Self::Arrow { thickness, .. } => {
                check_thickness(*thickness)?;
            }
            Self::Text { text, scale, .. } => {
                if text.is_empty() {
                    return Err(invalid_input("文字标注内容为空"));
                }
                if text.chars().count() > MAX_TEXT_CHARS {
                    return Err(invalid_input(format!(
                        "文字标注 {} 个字符，超过上限 {MAX_TEXT_CHARS}",
                        text.chars().count()
                    )));
                }
                if *scale == 0 || *scale > MAX_SCALE {
                    return Err(invalid_input(format!(
                        "文字放大倍率 {scale} 越界，允许 1..={MAX_SCALE}"
                    )));
                }
            }
            Self::Mosaic { block, .. } => {
                if *block == 0 || *block > MAX_MOSAIC_BLOCK {
                    return Err(invalid_input(format!(
                        "马赛克块大小 {block} 越界，允许 1..={MAX_MOSAIC_BLOCK}"
                    )));
                }
            }
        }
        Ok(())
    }
}

fn check_thickness(thickness: u32) -> Result<(), NkError> {
    if !(MIN_THICKNESS..=MAX_THICKNESS).contains(&thickness) {
        return Err(invalid_input(format!(
            "线宽 {thickness} 越界，允许 {MIN_THICKNESS}..={MAX_THICKNESS}"
        )));
    }
    Ok(())
}

/// 先整体自检再逐条绘制；任何一条非法都不动图（不会画一半）。
///
/// 返回真正画上去的图元数。
pub fn apply(image: &mut RgbaImage, annotations: &[Annotation]) -> Result<usize, NkError> {
    for item in annotations {
        item.validate()?;
    }
    for item in annotations {
        draw_one(image, item);
    }
    Ok(annotations.len())
}

/// 只画一条（`apply` 已保证参数合法）。
fn draw_one(image: &mut RgbaImage, item: &Annotation) {
    match item {
        Annotation::Rect {
            x,
            y,
            width,
            height,
            color,
            thickness,
        } => draw::rect(image, *x, *y, *width, *height, *color, *thickness),
        Annotation::Arrow {
            from,
            to,
            color,
            thickness,
        } => draw::arrow(image, *from, *to, *color, *thickness),
        Annotation::Text {
            x,
            y,
            text,
            color,
            scale,
        } => draw::text(image, *x, *y, text, *color, *scale),
        Annotation::Mosaic {
            x,
            y,
            width,
            height,
            block,
        } => draw::mosaic(image, *x, *y, *width, *height, *block),
    }
}

#[cfg(test)]
#[path = "annotate_tests.rs"]
mod tests;
