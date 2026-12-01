// SPDX-License-Identifier: Apache-2.0

//! `convert.rs`（T-M4-01）：图片格式互转。
//!
//! 关键约束（手册 §4.6）：**带 alpha 的图转 jpg 时必须显式合成背景色**，
//! 不许静默变黑。这里把 alpha 与非 alpha 两条路分开走，并在返回值里用
//! `alpha_flattened` 告诉调用方「这一步真的发生了」。

use image::{DynamicImage, ImageFormat as Fmt, ImageReader, Rgb, RgbImage, RgbaImage};
use serde::Serialize;
use std::io::Cursor;

use crate::Result;

/// 单张图解码后的像素上限（防 OOM：100 MP）。
pub const MAX_PIXELS: u64 = 100_000_000;
/// 输入字节上限（解码前先挡一道）。
pub const MAX_INPUT_BYTES: usize = 512 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Png,
    Jpeg,
    Webp,
    Gif,
    Bmp,
    Tiff,
}

impl Format {
    pub fn parse(label: &str) -> Result<Self> {
        match label.trim().to_ascii_lowercase().as_str() {
            "png" => Ok(Self::Png),
            "jpg" | "jpeg" => Ok(Self::Jpeg),
            "webp" => Ok(Self::Webp),
            "gif" => Ok(Self::Gif),
            "bmp" => Ok(Self::Bmp),
            "tif" | "tiff" => Ok(Self::Tiff),
            other => Err(crate::invalid_input(format!(
                "不支持的图片格式：{other}（可选 png/jpg/webp/gif/bmp/tiff）"
            ))),
        }
    }

    #[must_use]
    pub fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::Webp => "webp",
            Self::Gif => "gif",
            Self::Bmp => "bmp",
            Self::Tiff => "tiff",
        }
    }

    #[must_use]
    fn encoder(self) -> Fmt {
        match self {
            Self::Png => Fmt::Png,
            Self::Jpeg => Fmt::Jpeg,
            Self::Webp => Fmt::WebP,
            Self::Gif => Fmt::Gif,
            Self::Bmp => Fmt::Bmp,
            Self::Tiff => Fmt::Tiff,
        }
    }

    /// 该格式能否存 alpha。
    #[must_use]
    pub fn supports_alpha(self) -> bool {
        matches!(self, Self::Png | Self::Webp | Self::Gif | Self::Tiff)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConvertOptions {
    pub target: Format,
    /// 仅 jpg 用，1..=100。
    pub quality: u8,
    /// 合成背景色（RGB），alpha 被压掉时用它。
    pub background: [u8; 3],
}

impl ConvertOptions {
    #[must_use]
    pub fn new(target: Format) -> Self {
        Self {
            target,
            quality: 88,
            background: [255, 255, 255],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ConvertResult {
    pub bytes: Vec<u8>,
    pub source_format: String,
    pub target_format: &'static str,
    pub width: u32,
    pub height: u32,
    pub output_bytes: usize,
    /// 源有 alpha、目标不支持，已按 `background` 合成。
    pub alpha_flattened: bool,
}

/// 解码 → （必要时合 alpha）→ 编码。
pub fn convert(input: &[u8], options: &ConvertOptions) -> Result<ConvertResult> {
    if input.is_empty() {
        return Err(crate::invalid_input("空文件"));
    }
    if input.len() > MAX_INPUT_BYTES {
        return Err(crate::invalid_input(format!(
            "输入 {} 字节，超过上限 {MAX_INPUT_BYTES}",
            input.len()
        )));
    }
    if options.target == Format::Jpeg && !(1..=100).contains(&options.quality) {
        return Err(crate::invalid_input(format!(
            "jpg 质量必须在 1…100，收到 {}",
            options.quality
        )));
    }

    let guessed = image::guess_format(input)
        .map_err(|error| crate::invalid_input(format!("无法识别图片格式：{error}")))?;
    let source_format = format!("{guessed:?}").to_lowercase();
    let reader = ImageReader::new(Cursor::new(input))
        .with_guessed_format()
        .map_err(|error| crate::invalid_input(format!("无法识别图片格式：{error}")))?;
    let decoded = reader
        .decode()
        .map_err(|error| crate::invalid_input(format!("解码失败：{error}")))?;

    let pixels = u64::from(decoded.width()) * u64::from(decoded.height());
    if pixels > MAX_PIXELS {
        return Err(crate::invalid_input(format!(
            "图片 {pixels} 像素，超过上限 {MAX_PIXELS}（100 MP）"
        )));
    }

    let width = decoded.width();
    let height = decoded.height();
    let has_alpha = decoded.color().has_alpha();
    let flatten = has_alpha && !options.target.supports_alpha();

    let bytes = if flatten {
        let rgba = decoded.to_rgba8();
        let flattened = flatten_alpha(&rgba, options.background);
        encode(&DynamicImage::ImageRgb8(flattened), options)?
    } else if options.target == Format::Jpeg {
        encode(&DynamicImage::ImageRgb8(decoded.to_rgb8()), options)?
    } else {
        encode(&decoded, options)?
    };

    Ok(ConvertResult {
        output_bytes: bytes.len(),
        bytes,
        source_format,
        target_format: options.target.extension(),
        width,
        height,
        alpha_flattened: flatten,
    })
}

fn encode(image: &DynamicImage, options: &ConvertOptions) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    if options.target == Format::Jpeg {
        let mut encoder =
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, options.quality);
        encoder
            .encode_image(image)
            .map_err(|error| crate::invalid_input(format!("jpg 编码失败：{error}")))?;
        return Ok(out);
    }
    image
        .write_to(&mut Cursor::new(&mut out), options.target.encoder())
        .map_err(|error| crate::invalid_input(format!("编码失败：{error}")))?;
    Ok(out)
}

/// 用 `background` 合成：`out = c·a + bg·(1-a)`。
fn flatten_alpha(rgba: &RgbaImage, background: [u8; 3]) -> RgbImage {
    RgbImage::from_fn(rgba.width(), rgba.height(), |x, y| {
        let pixel = rgba.get_pixel(x, y);
        let alpha = u32::from(pixel[3]);
        let mix = |channel: usize| -> u8 {
            let value =
                u32::from(pixel[channel]) * alpha + u32::from(background[channel]) * (255 - alpha);
            u8::try_from(value / 255).unwrap_or(u8::MAX)
        };
        Rgb([mix(0), mix(1), mix(2)])
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgba};

    /// 半透明红：alpha=128，压在背景上应接近 `(255, 127, 127)`（白底）而不是黑。
    fn half_transparent_red() -> Vec<u8> {
        let image: RgbaImage = ImageBuffer::from_fn(4, 4, |_, _| Rgba([255u8, 0, 0, 128]));
        let mut out = Vec::new();
        DynamicImage::ImageRgba8(image)
            .write_to(&mut Cursor::new(&mut out), Fmt::Png)
            .expect("编码 png");
        out
    }

    #[test]
    fn test_alpha_png_to_jpg_composites_background_not_black() {
        let png = half_transparent_red();
        let options = ConvertOptions::new(Format::Jpeg);
        let result = convert(&png, &options).expect("能转");
        assert!(result.alpha_flattened, "必须报告 alpha 被合成");
        assert_eq!(result.target_format, "jpg");
        assert_eq!(result.width, 4);

        let decoded = image::load_from_memory(&result.bytes).expect("能解回");
        let pixel = decoded.to_rgb8().get_pixel(1, 1).0;
        assert!(
            pixel[0] > 200 && pixel[1] > 90 && pixel[1] < 170,
            "白底合成后应接近 (255,127,127)，实际 {pixel:?}"
        );
        assert!(pixel[1] > 40, "不能是黑底：{pixel:?}");
    }

    #[test]
    fn test_png_to_webp_keeps_alpha() {
        let png = half_transparent_red();
        let result = convert(&png, &ConvertOptions::new(Format::Webp)).expect("能转");
        assert!(!result.alpha_flattened, "webp 支持 alpha，不该合成");
        let decoded = image::load_from_memory(&result.bytes).expect("能解回");
        assert!(decoded.color().has_alpha());
        assert_eq!(decoded.to_rgba8().get_pixel(0, 0).0[3], 128);
    }

    #[test]
    fn test_opaque_png_to_bmp_is_not_flagged_as_flattened() {
        let image: RgbImage = ImageBuffer::from_fn(2, 2, |_, _| Rgb([10u8, 20, 30]));
        let mut png = Vec::new();
        DynamicImage::ImageRgb8(image)
            .write_to(&mut Cursor::new(&mut png), Fmt::Png)
            .expect("编码");
        let result = convert(&png, &ConvertOptions::new(Format::Bmp)).expect("能转");
        assert!(!result.alpha_flattened);
        assert_eq!(result.target_format, "bmp");
    }

    #[test]
    fn test_alpha_format_matrix_from_contract() {
        for label in ["png", "jpg", "webp", "gif", "bmp", "tiff"] {
            let format = Format::parse(label).expect("六个格式都要认");
            assert_eq!(format.extension(), label.replace("jpeg", "jpg"));
        }
        assert!(Format::Png.supports_alpha());
        assert!(!Format::Jpeg.supports_alpha());
        assert!(!Format::Bmp.supports_alpha());
    }

    #[test]
    fn test_unknown_format_and_bad_quality_are_1001() {
        assert_eq!(Format::parse("heic").unwrap_err().code, 1001);
        let png = half_transparent_red();
        let mut options = ConvertOptions::new(Format::Jpeg);
        options.quality = 0;
        assert_eq!(convert(&png, &options).unwrap_err().code, 1001);
    }

    #[test]
    fn test_empty_and_garbage_input_are_1001() {
        assert_eq!(
            convert(&[], &ConvertOptions::new(Format::Png))
                .unwrap_err()
                .code,
            1001
        );
        let err = convert(b"not an image", &ConvertOptions::new(Format::Png)).unwrap_err();
        assert_eq!(err.code, 1001);
        assert!(err.message.contains("无法识别图片格式"), "{}", err.message);
    }

    #[test]
    fn test_quality_changes_output_size() {
        let image: RgbImage = ImageBuffer::from_fn(64, 64, |x, y| {
            Rgb([(x * 4) as u8, (y * 4) as u8, ((x + y) * 2) as u8])
        });
        let mut png = Vec::new();
        DynamicImage::ImageRgb8(image)
            .write_to(&mut Cursor::new(&mut png), Fmt::Png)
            .expect("编码");

        let mut low = ConvertOptions::new(Format::Jpeg);
        low.quality = 20;
        let mut high = ConvertOptions::new(Format::Jpeg);
        high.quality = 95;
        let small = convert(&png, &low).expect("低质量").output_bytes;
        let large = convert(&png, &high).expect("高质量").output_bytes;
        assert!(small < large, "低质量应更小：{small} vs {large}");
    }
}
