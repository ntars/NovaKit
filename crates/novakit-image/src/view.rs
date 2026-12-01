// SPDX-License-Identifier: Apache-2.0

//! `view.rs`（T-M4-03）：查看器用的「缩放 + 旋转」。
//!
//! 不 OOM 的关键不是「解码后判断」，而是**先只读 header 拿尺寸**（`probe`），
//! 超上限直接返回 1001，一个像素都不分配。100 MP 以上的图在查看器里没有意义。

use crate::Result;
use crate::resize::{Output, encode};
use image::{DynamicImage, ImageReader};
use serde::Serialize;
use std::io::Cursor;

/// 查看上限：100 MP。超过就不解码。
pub const MAX_VIEW_PIXELS: u64 = 100_000_000;
/// 默认长边。
pub const DEFAULT_MAX_SIDE: u32 = 2048;
/// 允许的长边下限（再小就看不清了）。
pub const MIN_MAX_SIDE: u32 = 16;
/// 允许的长边上限。
pub const MAX_MAX_SIDE: u32 = 16_384;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ViewOptions {
    pub max_side: u32,
    /// 0 / 90 / 180 / 270，顺时针。
    pub rotate: u16,
}

impl Default for ViewOptions {
    fn default() -> Self {
        Self {
            max_side: DEFAULT_MAX_SIDE,
            rotate: 0,
        }
    }
}

impl ViewOptions {
    #[must_use]
    pub fn new(max_side: u32, rotate: u16) -> Self {
        Self { max_side, rotate }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ViewResult {
    pub bytes: Vec<u8>,
    pub format: String,
    pub source_width: u32,
    pub source_height: u32,
    pub width: u32,
    pub height: u32,
    pub rotate: u16,
    pub scaled: bool,
    pub pixels: u64,
}

/// 只读 header 拿尺寸，不解码像素。
///
/// 先自己扫 png/jpeg/gif/bmp 的 header——比 `into_dimensions` 更宽容（后者要求
/// PNG 必须带 IDAT、JPEG 必须能过完整 header 链），且完全不分配像素缓冲。
pub fn probe(input: &[u8]) -> Result<(u32, u32)> {
    if input.is_empty() {
        return Err(crate::invalid_input("空文件"));
    }
    if let Some(dimensions) = header_dimensions(input) {
        return Ok(dimensions);
    }
    let reader = ImageReader::new(Cursor::new(input))
        .with_guessed_format()
        .map_err(|error| crate::invalid_input(format!("无法识别图片格式：{error}")))?;
    reader
        .into_dimensions()
        .map_err(|error| crate::invalid_input(format!("读取图片尺寸失败：{error}")))
}

fn header_dimensions(input: &[u8]) -> Option<(u32, u32)> {
    if input.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        if input.get(12..16)? != b"IHDR" {
            return None;
        }
        let width = u32::from_be_bytes(input.get(16..20)?.try_into().ok()?);
        let height = u32::from_be_bytes(input.get(20..24)?.try_into().ok()?);
        return Some((width, height));
    }
    if input.starts_with(&[0xFF, 0xD8]) {
        return jpeg_dimensions(input);
    }
    if input.starts_with(b"GIF8") {
        let width = u32::from(u16::from_le_bytes(input.get(6..8)?.try_into().ok()?));
        let height = u32::from(u16::from_le_bytes(input.get(8..10)?.try_into().ok()?));
        return Some((width, height));
    }
    if input.starts_with(b"BM") && input.len() >= 26 {
        let width = i32::from_le_bytes(input.get(18..22)?.try_into().ok()?);
        let height = i32::from_le_bytes(input.get(22..26)?.try_into().ok()?);
        if width > 0 && height != 0 {
            return Some((
                u32::try_from(width).ok()?,
                u32::try_from(height.abs()).ok()?,
            ));
        }
    }
    None
}

/// 顺着 JPEG 段链找 SOF，只读段头，不进熵编码数据。
fn jpeg_dimensions(input: &[u8]) -> Option<(u32, u32)> {
    let mut index = 2;
    while index + 9 <= input.len() {
        if input[index] != 0xFF {
            index += 1;
            continue;
        }
        let marker = input[index + 1];
        if matches!(marker, 0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF) {
            let height = u32::from(u16::from_be_bytes(
                input.get(index + 5..index + 7)?.try_into().ok()?,
            ));
            let width = u32::from(u16::from_be_bytes(
                input.get(index + 7..index + 9)?.try_into().ok()?,
            ));
            return Some((width, height));
        }
        if matches!(marker, 0xD9 | 0xDA) {
            return None;
        }
        let length = usize::from(u16::from_be_bytes(
            input.get(index + 2..index + 4)?.try_into().ok()?,
        ));
        index += 2 + length.max(2);
    }
    None
}

/// 预检 → 解码 → 缩放 → 旋转 → 编码（保持源格式）。
pub fn render(input: &[u8], options: &ViewOptions) -> Result<ViewResult> {
    validate(options)?;
    let (source_width, source_height) = probe(input)?;
    let pixels = u64::from(source_width) * u64::from(source_height);
    if pixels > MAX_VIEW_PIXELS {
        return Err(crate::invalid_input(format!(
            "图片 {source_width}×{source_height} = {pixels} 像素，超过查看上限 {MAX_VIEW_PIXELS}（100 MP）；未解码，未占用内存"
        )));
    }

    let format = image::guess_format(input)
        .map_err(|error| crate::invalid_input(format!("无法识别图片格式：{error}")))?;
    let image = image::load_from_memory(input)
        .map_err(|error| crate::invalid_input(format!("解码失败：{error}")))?;

    let scaled = image.width().max(image.height()) > options.max_side;
    let image = if scaled {
        image.resize(
            options.max_side,
            options.max_side,
            image::imageops::FilterType::Triangle,
        )
    } else {
        image
    };
    let image = rotate(image, options.rotate);
    let bytes = encode(&image, Output::from_source(format))?;

    Ok(ViewResult {
        width: image.width(),
        height: image.height(),
        bytes,
        format: format!("{format:?}").to_lowercase(),
        source_width,
        source_height,
        rotate: options.rotate,
        scaled,
        pixels,
    })
}

fn validate(options: &ViewOptions) -> Result<()> {
    if !(MIN_MAX_SIDE..=MAX_MAX_SIDE).contains(&options.max_side) {
        return Err(crate::invalid_input(format!(
            "长边必须在 {MIN_MAX_SIDE}…{MAX_MAX_SIDE} 之间，收到 {}",
            options.max_side
        )));
    }
    if !matches!(options.rotate, 0 | 90 | 180 | 270) {
        return Err(crate::invalid_input(format!(
            "旋转角只能是 0/90/180/270，收到 {}",
            options.rotate
        )));
    }
    Ok(())
}

fn rotate(image: DynamicImage, degrees: u16) -> DynamicImage {
    match degrees {
        90 => image::DynamicImage::ImageRgba8(image::imageops::rotate90(&image.to_rgba8())),
        180 => image::DynamicImage::ImageRgba8(image::imageops::rotate180(&image.to_rgba8())),
        270 => image::DynamicImage::ImageRgba8(image::imageops::rotate270(&image.to_rgba8())),
        _ => image,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resize;
    use image::{ImageBuffer, RgbImage};

    fn png(width: u32, height: u32) -> Vec<u8> {
        let image: RgbImage = ImageBuffer::from_fn(width, height, |x, y| {
            image::Rgb([(x % 251) as u8, (y % 251) as u8, 40])
        });
        resize::encode(&DynamicImage::ImageRgb8(image), Output::Png).expect("编码")
    }

    /// 只拼一张「header 声称 20000×20000」的 PNG：签名 + IHDR + IEND，没有任何 IDAT。
    /// 用来证明 `render` 在解码前就按 header 拒绝了，而不是先把 4 亿像素塞进内存。
    fn header_only_png(width: u32, height: u32) -> Vec<u8> {
        let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        let mut ihdr = Vec::from(*b"IHDR");
        ihdr.extend_from_slice(&width.to_be_bytes());
        ihdr.extend_from_slice(&height.to_be_bytes());
        ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
        out.extend_from_slice(&13u32.to_be_bytes());
        out.extend_from_slice(&ihdr);
        out.extend_from_slice(&crc32(&ihdr).to_be_bytes());
        let iend = Vec::from(*b"IEND");
        out.extend_from_slice(&0u32.to_be_bytes());
        out.extend_from_slice(&iend);
        out.extend_from_slice(&crc32(&iend).to_be_bytes());
        out
    }

    fn crc32(data: &[u8]) -> u32 {
        let mut crc = 0xFFFF_FFFFu32;
        for byte in data {
            crc ^= u32::from(*byte);
            for _ in 0..8 {
                let mask = (crc & 1).wrapping_neg();
                crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
            }
        }
        !crc
    }

    #[test]
    fn test_view_probe_reads_dimensions_without_pixels() {
        let (width, height) = probe(&header_only_png(300, 200)).expect("只读 header");
        assert_eq!((width, height), (300, 200));
    }

    #[test]
    fn test_view_over_100mp_is_rejected_before_decode() {
        let huge = header_only_png(20_000, 20_000);
        let err = render(&huge, &ViewOptions::default()).unwrap_err();
        assert_eq!(err.code, 1001);
        assert!(
            err.message.contains("400000000") && err.message.contains("未解码"),
            "{}",
            err.message
        );
    }

    #[test]
    fn test_view_rotations_swap_dimensions() {
        let source = png(64, 32);
        let result = render(&source, &ViewOptions::new(1024, 90)).expect("转 90");
        assert_eq!((result.width, result.height), (32, 64));
        assert!(!result.scaled);
        assert_eq!((result.source_width, result.source_height), (64, 32));

        let result = render(&source, &ViewOptions::new(1024, 270)).expect("转 270");
        assert_eq!((result.width, result.height), (32, 64));

        let result = render(&source, &ViewOptions::new(1024, 180)).expect("转 180");
        assert_eq!((result.width, result.height), (64, 32));
    }

    #[test]
    fn test_view_scales_to_max_side() {
        let source = png(400, 200);
        let result = render(&source, &ViewOptions::new(100, 0)).expect("缩放");
        assert!(result.scaled);
        assert_eq!((result.width, result.height), (100, 50));
        let decoded = image::load_from_memory(&result.bytes).expect("解回");
        assert_eq!((decoded.width(), decoded.height()), (100, 50));
    }

    #[test]
    fn test_view_small_image_is_not_scaled() {
        let source = png(30, 20);
        let result = render(&source, &ViewOptions::new(2048, 0)).expect("不缩");
        assert!(!result.scaled);
        assert_eq!(result.pixels, 600);
    }

    #[test]
    fn test_view_rejects_bad_rotation_and_bad_max_side() {
        let source = png(8, 8);
        assert_eq!(
            render(&source, &ViewOptions::new(1024, 45))
                .unwrap_err()
                .code,
            1001
        );
        assert_eq!(
            render(&source, &ViewOptions::new(4, 0)).unwrap_err().code,
            1001
        );
        assert_eq!(render(&[], &ViewOptions::default()).unwrap_err().code, 1001);
    }
}
