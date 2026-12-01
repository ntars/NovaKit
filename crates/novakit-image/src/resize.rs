// SPDX-License-Identifier: Apache-2.0

//! `resize.rs`：真缩放（替换原 `Ok(input.to_vec())` 假实现）。
//!
//! 只做「解码 → 缩放 → 按原格式编码」。查看器用的 header 预检与旋转在 `view.rs`。

use crate::Result;
use image::{DynamicImage, ImageFormat as Fmt};
use std::io::Cursor;

/// 输出格式：与源一致；未知源按 png。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Output {
    Png,
    Jpeg,
}

impl Output {
    #[must_use]
    pub fn from_source(format: Fmt) -> Self {
        if format == Fmt::Jpeg {
            Self::Jpeg
        } else {
            Self::Png
        }
    }

    /// jpg 走 90 质量，够看又不至于糊。
    pub const JPEG_QUALITY: u8 = 90;
}

/// 解码并按源格式重新编码一张图。
pub fn encode(image: &DynamicImage, output: Output) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    if output == Output::Jpeg {
        let mut encoder =
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, Output::JPEG_QUALITY);
        encoder
            .encode_image(image)
            .map_err(|error| crate::invalid_input(format!("jpg 编码失败：{error}")))?;
        return Ok(out);
    }
    image
        .write_to(&mut Cursor::new(&mut out), Fmt::Png)
        .map_err(|error| crate::invalid_input(format!("png 编码失败：{error}")))?;
    Ok(out)
}

/// 缩放到**精确**宽高（会改变纵横比，调用方自负）。
pub fn resize_image(input: &[u8], width: u32, height: u32) -> Result<Vec<u8>> {
    if input.is_empty() {
        return Err(crate::invalid_input("空文件"));
    }
    if width == 0 || height == 0 {
        return Err(crate::invalid_input(format!("无效尺寸 {width}×{height}")));
    }
    let format = image::guess_format(input)
        .map_err(|error| crate::invalid_input(format!("无法识别图片格式：{error}")))?;
    let image = image::load_from_memory(input)
        .map_err(|error| crate::invalid_input(format!("解码失败：{error}")))?;
    let resized = image.resize_exact(width, height, image::imageops::FilterType::Lanczos3);
    encode(&resized, Output::from_source(format))
}

/// 等比缩到长边不超过 `max_size`；本来就小则原样返回字节（不重编码、不掉画质）。
pub fn resize_to_max(input: &[u8], max_size: u32) -> Result<Vec<u8>> {
    if input.is_empty() {
        return Err(crate::invalid_input("空文件"));
    }
    if max_size == 0 {
        return Err(crate::invalid_input("最大边长不能为 0"));
    }
    let format = image::guess_format(input)
        .map_err(|error| crate::invalid_input(format!("无法识别图片格式：{error}")))?;
    let image = image::load_from_memory(input)
        .map_err(|error| crate::invalid_input(format!("解码失败：{error}")))?;
    if image.width().max(image.height()) <= max_size {
        return Ok(input.to_vec());
    }
    let scaled = image.resize(max_size, max_size, image::imageops::FilterType::Lanczos3);
    encode(&scaled, Output::from_source(format))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, RgbImage};

    fn png(width: u32, height: u32) -> Vec<u8> {
        let image: RgbImage = ImageBuffer::from_fn(width, height, |x, y| {
            image::Rgb([(x % 251) as u8, (y % 251) as u8, 100])
        });
        encode(&DynamicImage::ImageRgb8(image), Output::Png).expect("编码")
    }

    #[test]
    fn test_resize_image_really_changes_dimensions() {
        let source = png(200, 100);
        let out = resize_image(&source, 50, 50).expect("能缩");
        let decoded = image::load_from_memory(&out).expect("能解");
        assert_eq!((decoded.width(), decoded.height()), (50, 50));
    }

    #[test]
    fn test_resize_to_max_keeps_aspect_ratio() {
        let source = png(400, 200);
        let out = resize_to_max(&source, 100).expect("能缩");
        let decoded = image::load_from_memory(&out).expect("能解");
        assert_eq!((decoded.width(), decoded.height()), (100, 50));
    }

    #[test]
    fn test_resize_to_max_leaves_small_image_untouched() {
        let source = png(10, 10);
        let out = resize_to_max(&source, 100).expect("不缩");
        assert_eq!(out, source, "已在边长内必须原样返回，不重编码");
    }

    #[test]
    fn test_resize_rejects_zero_and_empty() {
        assert_eq!(resize_image(&[], 10, 10).unwrap_err().code, 1001);
        assert_eq!(resize_image(b"x", 0, 10).unwrap_err().code, 1001);
        assert_eq!(resize_to_max(&png(4, 4), 0).unwrap_err().code, 1001);
    }
}
