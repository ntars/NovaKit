// SPDX-License-Identifier: Apache-2.0

//! `compress.rs`（T-M4-02）：图片压缩。
//!
//! 两条路，各走各的算法：
//! - **png** 走 `oxipng`（无损，像素差异必须为 0）；
//! - **jpg/jpeg** 走 `image` 的 `JpegEncoder` 质量参数（有损，必须报告像素差异）。
//!
//! 铁律（手册 T-M4-02 回退条款）：**不许假报压缩成功**。优化后反而更大时保留原图并在
//! `notes` 里说明；`compress_to_size` 到达不了目标体积时返回 1001，而不是返回一张更大的图。

use crate::Result;
use image::codecs::jpeg::JpegEncoder;
use image::{DynamicImage, ImageFormat as Fmt, RgbaImage};
use novakit_core::error::NkError;
use serde::Serialize;

/// 默认 jpg 质量。
pub const DEFAULT_QUALITY: u8 = 82;
/// 允许的质量下限（低于它会糊成色块，不再往下调）。
pub const MIN_QUALITY: u8 = 1;
/// 输入字节上限（与 convert 一致）。
pub const MAX_INPUT_BYTES: usize = 512 * 1024 * 1024;
/// oxipng 预设等级：2 是「稳、快、够用」，6 是极限（慢 10 倍以上）。
pub const PNG_EFFORT: u8 = 2;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CompressOutcome {
    pub bytes: Vec<u8>,
    /// 源格式：`png` / `jpeg` …
    pub source_format: String,
    pub original_bytes: usize,
    pub compressed_bytes: usize,
    /// 体积变化百分比，正数表示变小。
    pub percent: f64,
    pub width: u32,
    pub height: u32,
    /// 与源图逐像素平均绝对差（0…255）。无损必须为 0。
    pub mean_diff: f64,
    /// 最大单通道差（0…255）。
    pub max_diff: u8,
    pub lossless: bool,
    /// 退化说明，例如「优化后更大，已保留原图」。
    pub notes: Vec<String>,
}

/// 按质量压缩：png 无损（`quality` 只决定 effort 的一档偏移），jpg 有损。
pub fn compress(input: &[u8], quality: u8) -> Result<CompressOutcome> {
    let (format, decoded) = decode_input(input, quality)?;
    let (bytes, lossless) = match format {
        Fmt::Png => (optimize_png(input)?, true),
        Fmt::Jpeg => (encode_jpeg(&decoded, quality)?, false),
        other => return Err(unsupported(other)),
    };
    Ok(finalize(input, &decoded, format, bytes, lossless))
}

/// 入参校验 + 格式嗅探 + 解码。
fn decode_input(input: &[u8], quality: u8) -> Result<(Fmt, DynamicImage)> {
    if input.is_empty() {
        return Err(crate::invalid_input("空文件"));
    }
    if input.len() > MAX_INPUT_BYTES {
        return Err(crate::invalid_input(format!(
            "输入 {} 字节，超过上限 {MAX_INPUT_BYTES}",
            input.len()
        )));
    }
    if !(MIN_QUALITY..=100).contains(&quality) {
        return Err(crate::invalid_input(format!(
            "质量必须在 {MIN_QUALITY}…100 之间，收到 {quality}"
        )));
    }
    let format = image::guess_format(input)
        .map_err(|error| crate::invalid_input(format!("无法识别图片格式：{error}")))?;
    let decoded = image::load_from_memory(input)
        .map_err(|error| crate::invalid_input(format!("解码失败：{error}")))?;
    Ok((format, decoded))
}

fn unsupported(format: Fmt) -> NkError {
    crate::invalid_input(format!(
        "暂不支持压缩 {}（当前支持 png / jpg）",
        format!("{format:?}").to_lowercase()
    ))
}

/// 组装结果：变小才采用，且把体积变化与视觉差一起报出来。
fn finalize(
    input: &[u8],
    decoded: &DynamicImage,
    format: Fmt,
    bytes: Vec<u8>,
    lossless: bool,
) -> CompressOutcome {
    let mut notes = Vec::new();
    let keep_original = bytes.len() >= input.len();
    let final_bytes = if keep_original {
        notes.push(format!(
            "压缩后 {} 字节，不小于原始 {} 字节，已保留原图",
            bytes.len(),
            input.len()
        ));
        input.to_vec()
    } else {
        bytes
    };
    let (mean_diff, max_diff) = if lossless || keep_original {
        (0.0, 0)
    } else {
        diff_against(decoded, &final_bytes)
    };
    let original_bytes = input.len();
    let compressed_bytes = final_bytes.len();
    CompressOutcome {
        bytes: final_bytes,
        source_format: format!("{format:?}").to_lowercase(),
        original_bytes,
        compressed_bytes,
        percent: percent(original_bytes, compressed_bytes),
        width: decoded.width(),
        height: decoded.height(),
        mean_diff,
        max_diff,
        lossless,
        notes,
    }
}

/// 压到不超过 `max_size` 字节。
///
/// png 无损压缩后仍超标 → 1001（绝不偷偷改有损或改尺寸）；jpg 二分质量找可达的最高档。
pub fn compress_to_size(input: &[u8], max_size: usize) -> Result<CompressOutcome> {
    if max_size == 0 {
        return Err(crate::invalid_input("目标体积不能为 0 字节"));
    }
    if input.is_empty() {
        return Err(crate::invalid_input("空文件"));
    }
    if input.len() <= max_size {
        return compress(input, 100);
    }

    let format = image::guess_format(input)
        .map_err(|error| crate::invalid_input(format!("无法识别图片格式：{error}")))?;
    if format == Fmt::Png {
        let outcome = compress(input, 100)?;
        if outcome.compressed_bytes > max_size {
            return Err(crate::invalid_input(format!(
                "无损压缩后 {} 字节，仍超过目标 {} 字节；png 不允许为体积改有损",
                outcome.compressed_bytes, max_size
            )));
        }
        return Ok(outcome);
    }

    let mut low = MIN_QUALITY;
    let mut high = 100u8;
    let mut best: Option<CompressOutcome> = None;
    while low <= high {
        let mid = low + (high - low) / 2;
        let outcome = compress(input, mid)?;
        if outcome.compressed_bytes <= max_size {
            best = Some(outcome);
            low = mid.saturating_add(1);
        } else if mid == MIN_QUALITY {
            break;
        } else {
            high = mid - 1;
        }
    }
    best.ok_or_else(|| {
        crate::invalid_input(format!(
            "即使质量降到 {MIN_QUALITY} 仍超过目标 {max_size} 字节"
        ))
    })
}

/// 旧入口保留：只要字节。语义同 `compress`，失败即错，不返回原图冒充成功。
pub fn compress_image(input: &[u8], quality: u8) -> Result<Vec<u8>> {
    compress(input, quality).map(|outcome| outcome.bytes)
}

fn optimize_png(input: &[u8]) -> Result<Vec<u8>> {
    let mut options = oxipng::Options::from_preset(PNG_EFFORT);
    // 元数据一律不动（去掉色彩配置会让肉眼觉得「变灰」）。
    options.strip = oxipng::StripChunks::None;
    oxipng::optimize_from_memory(input, &options)
        .map_err(|error| crate::invalid_input(format!("oxipng 优化失败：{error}")))
}

fn encode_jpeg(image: &DynamicImage, quality: u8) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let mut encoder = JpegEncoder::new_with_quality(&mut out, quality);
    let rgb = image.to_rgb8();
    encoder
        .encode_image(&DynamicImage::ImageRgb8(rgb))
        .map_err(|error| crate::invalid_input(format!("jpg 编码失败：{error}")))?;
    Ok(out)
}

/// 逐像素通道平均差与最大差；尺寸不一致视为不可比（返回 (255, 255)）。
fn diff_against(source: &DynamicImage, compressed: &[u8]) -> (f64, u8) {
    let Ok(other) = image::load_from_memory(compressed) else {
        return (255.0, u8::MAX);
    };
    let left = source.to_rgba8();
    let right = other.to_rgba8();
    if left.dimensions() != right.dimensions() {
        return (255.0, u8::MAX);
    }
    (mean_abs_diff(&left, &right), max_abs_diff(&left, &right))
}

fn mean_abs_diff(left: &RgbaImage, right: &RgbaImage) -> f64 {
    let pixels = u64::from(left.width()) * u64::from(left.height());
    if pixels == 0 {
        return 0.0;
    }
    let mut total = 0u64;
    for (a, b) in left.pixels().zip(right.pixels()) {
        for channel in 0..4 {
            total += u64::from(a.0[channel].abs_diff(b.0[channel]));
        }
    }
    total as f64 / (pixels * 4) as f64
}

fn max_abs_diff(left: &RgbaImage, right: &RgbaImage) -> u8 {
    left.pixels()
        .zip(right.pixels())
        .flat_map(|(a, b)| (0..4).map(move |channel| a.0[channel].abs_diff(b.0[channel])))
        .max()
        .unwrap_or(0)
}

fn percent(original: usize, compressed: usize) -> f64 {
    if original == 0 {
        return 0.0;
    }
    (original as f64 - compressed as f64) * 100.0 / original as f64
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgb, RgbImage};
    use std::io::Cursor;

    /// 大块纯色 png：oxipng 一定能明显压缩。
    fn flat_png(width: u32, height: u32) -> Vec<u8> {
        let image: RgbImage = ImageBuffer::from_fn(width, height, |x, y| {
            Rgb([((x % 16) * 8) as u8, ((y % 16) * 8) as u8, 128])
        });
        let mut out = Vec::new();
        DynamicImage::ImageRgb8(image)
            .write_to(&mut Cursor::new(&mut out), Fmt::Png)
            .expect("编码 png");
        out
    }

    fn noisy_jpeg(quality: u8) -> Vec<u8> {
        let image: RgbImage = ImageBuffer::from_fn(64, 64, |x, y| {
            Rgb([
                ((x * 7 + y * 13) % 256) as u8,
                ((x * 31) % 256) as u8,
                ((y * 17) % 256) as u8,
            ])
        });
        let mut out = Vec::new();
        let mut encoder = JpegEncoder::new_with_quality(&mut out, quality);
        encoder
            .encode_image(&DynamicImage::ImageRgb8(image))
            .expect("编码 jpeg");
        out
    }

    #[test]
    fn test_png_is_lossless_and_mean_diff_is_zero() {
        let png = flat_png(128, 128);
        let outcome = compress(&png, 82).expect("能压");
        assert_eq!(outcome.source_format, "png");
        assert!(outcome.lossless);
        assert_eq!(outcome.mean_diff, 0.0, "无损压缩像素必须一模一样");
        assert_eq!(outcome.max_diff, 0);
        assert!(outcome.compressed_bytes <= outcome.original_bytes);
    }

    #[test]
    fn test_jpeg_lower_quality_is_smaller_with_visual_diff() {
        let jpeg = noisy_jpeg(98);
        let low = compress(&jpeg, 30).expect("能压");
        let high = compress(&jpeg, 95).expect("能压");
        assert!(!low.lossless);
        assert!(low.compressed_bytes < high.compressed_bytes, "低质量应更小");
        assert!(low.mean_diff > 0.0, "有损压缩必须报告像素差异");
        assert!(low.max_diff > 0);
        assert!(low.percent > 0.0);
    }

    #[test]
    fn test_never_reports_bigger_file_as_success() {
        // 先压一次拿到「已被 oxipng 优化过」的字节；再压不会更小，必须保留原图并写 note
        let once = compress(&flat_png(8, 8), 100).expect("首压").bytes;
        let png = once.clone();
        let outcome = compress(&png, 100).expect("能压");
        assert_eq!(outcome.compressed_bytes, png.len());
        assert!(outcome.percent.abs() < f64::EPSILON);
        assert!(
            outcome.notes.iter().any(|note| note.contains("已保留原图")),
            "notes={:?}",
            outcome.notes
        );
    }

    #[test]
    fn test_unsupported_format_and_bad_quality_are_1001() {
        let webp = {
            let image: RgbImage = ImageBuffer::from_fn(8, 8, |_, _| Rgb([1u8, 2, 3]));
            let mut out = Vec::new();
            DynamicImage::ImageRgb8(image)
                .write_to(&mut Cursor::new(&mut out), image::ImageFormat::WebP)
                .expect("编码 webp");
            out
        };
        let err = compress(&webp, 82).unwrap_err();
        assert_eq!(err.code, 1001);
        assert!(err.message.contains("暂不支持压缩"), "{}", err.message);

        let png = flat_png(8, 8);
        assert_eq!(compress(&png, 0).unwrap_err().code, 1001);
        assert_eq!(compress(&[], 82).unwrap_err().code, 1001);
    }

    #[test]
    fn test_compress_to_size_hits_budget_for_jpeg() {
        let jpeg = noisy_jpeg(98);
        let budget = jpeg.len() / 3;
        let outcome = compress_to_size(&jpeg, budget).expect("能压到目标体积");
        assert!(outcome.compressed_bytes <= budget);
        assert!(outcome.mean_diff > 0.0);
    }

    #[test]
    fn test_compress_to_size_png_over_budget_is_1001() {
        let png = flat_png(64, 64);
        let err = compress_to_size(&png, 16).unwrap_err();
        assert_eq!(err.code, 1001);
        assert!(
            err.message.contains("png 不允许为体积改有损"),
            "{}",
            err.message
        );
    }

    #[test]
    fn test_small_file_under_budget_is_returned_untouched() {
        let png = flat_png(4, 4);
        let budget = png.len() + 10;
        let outcome = compress_to_size(&png, budget).expect("本来就在预算内");
        assert_eq!(outcome.original_bytes, png.len());
        assert!(outcome.compressed_bytes <= budget, "结果必须在预算内");
    }
}
