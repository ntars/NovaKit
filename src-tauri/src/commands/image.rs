// SPDX-License-Identifier: Apache-2.0

//! image 域命令：`cmd_image_convert`（T-M4-01）。

use novakit_core::error::NkError;
use novakit_core::fs::safe_fs::{RealFs, SafeFs};
use novakit_image::batch::{self, BatchReport, Operation};
use novakit_image::compress::{self, CompressOutcome};
use novakit_image::convert::{self, ConvertOptions, Format, MAX_INPUT_BYTES};
use novakit_image::view::{self, ViewOptions, ViewResult};
use serde::Serialize;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::State;

#[derive(Debug, Serialize)]
pub struct ConvertItem {
    pub source: String,
    pub target: String,
    pub bytes: usize,
    pub source_format: String,
    pub width: u32,
    pub height: u32,
    pub alpha_flattened: bool,
}

#[tauri::command]
pub fn cmd_image_convert(
    fs: State<'_, Arc<RealFs>>,
    files: Vec<String>,
    format: String,
    quality: Option<u8>,
    background: Option<Value>,
) -> Result<Vec<ConvertItem>, NkError> {
    let target = Format::parse(&format)?;
    if files.is_empty() {
        return Err(novakit_image::invalid_input("没有要转换的文件"));
    }
    let mut options = ConvertOptions::new(target);
    if let Some(q) = quality {
        options.quality = q;
    }
    if let Some(bg) = background {
        if let Value::Array(arr) = bg {
            if arr.len() == 3 {
                let r = arr[0].as_u64().unwrap_or(255) as u8;
                let g = arr[1].as_u64().unwrap_or(255) as u8;
                let b = arr[2].as_u64().unwrap_or(255) as u8;
                options.background = [r, g, b];
            }
        }
    }
    let mut out = Vec::with_capacity(files.len());
    for file in files {
        let source = PathBuf::from(&file);
        let input = fs
            .inner()
            .as_ref()
            .read_bytes(&source, MAX_INPUT_BYTES as u64)?;
        let result = convert::convert(&input, &options)?;
        let destination = target_path(&source, target);
        fs.inner()
            .as_ref()
            .write_atomic(&destination, &result.bytes)?;
        out.push(ConvertItem {
            source: source.to_string_lossy().into_owned(),
            target: destination.to_string_lossy().into_owned(),
            bytes: result.output_bytes,
            source_format: result.source_format,
            width: result.width,
            height: result.height,
            alpha_flattened: result.alpha_flattened,
        });
    }
    Ok(out)
}

#[derive(Debug, Serialize)]
pub struct CompressItem {
    pub source: String,
    pub target: String,
    pub source_format: String,
    pub original_bytes: usize,
    pub compressed_bytes: usize,
    pub percent: f64,
    pub mean_diff: f64,
    pub max_diff: u8,
    pub lossless: bool,
    pub notes: Vec<String>,
}

impl CompressItem {
    fn new(source: &Path, target: &Path, outcome: &CompressOutcome) -> Self {
        Self {
            source: source.to_string_lossy().into_owned(),
            target: target.to_string_lossy().into_owned(),
            source_format: outcome.source_format.clone(),
            original_bytes: outcome.original_bytes,
            compressed_bytes: outcome.compressed_bytes,
            percent: outcome.percent,
            mean_diff: outcome.mean_diff,
            max_diff: outcome.max_diff,
            lossless: outcome.lossless,
            notes: outcome.notes.clone(),
        }
    }
}

/// `cmd_image_compress`（T-M4-02）：就地旁边写一份压缩副本，原图不动。
#[tauri::command]
pub fn cmd_image_compress(
    fs: State<'_, Arc<RealFs>>,
    path: String,
    quality: Option<u8>,
    max_size: Option<u64>,
) -> Result<CompressItem, NkError> {
    let source = PathBuf::from(&path);
    let input = fs
        .inner()
        .as_ref()
        .read_bytes(&source, compress::MAX_INPUT_BYTES as u64)?;
    let outcome = match (quality, max_size) {
        (_, Some(max)) => compress::compress_to_size(&input, max as usize)?,
        (Some(q), None) => compress::compress(&input, q)?,
        (None, None) => compress::compress(&input, compress::DEFAULT_QUALITY)?,
    };
    let extension = outcome.source_format.as_str().replace("jpeg", "jpg");
    let destination = suffixed_path(&source, "compressed", &extension);
    fs.inner()
        .as_ref()
        .write_atomic(&destination, &outcome.bytes)?;
    Ok(CompressItem::new(&source, &destination, &outcome))
}

/// 通用命名：`{stem}-{suffix}[.ext]`，撞名补 `-N`，绝不覆盖。
fn suffixed_path(source: &Path, suffix: &str, extension: &str) -> PathBuf {
    let parent = source.parent().map_or_else(PathBuf::new, Path::to_path_buf);
    let stem = source
        .file_stem()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "image".to_string());
    for index in 0..1000 {
        let name = if index == 0 {
            format!("{stem}-{suffix}.{extension}")
        } else {
            format!("{stem}-{suffix}-{index}.{extension}")
        };
        let candidate = parent.join(name);
        if candidate != source && !candidate.exists() {
            return candidate;
        }
    }
    parent.join(format!(
        "{stem}-{suffix}-{}.{}",
        std::process::id(),
        extension
    ))
}

#[derive(Debug, Serialize)]
pub struct ViewItem {
    pub source: String,
    pub format: String,
    pub source_width: u32,
    pub source_height: u32,
    pub width: u32,
    pub height: u32,
    pub pixels: u64,
    pub scaled: bool,
    pub rotate: u16,
    pub bytes: usize,
}

/// `cmd_image_view`（T-M4-03）：只回报「看这张图要显示成多大」，不把整张图回灌前端。
#[tauri::command]
pub fn cmd_image_view(
    fs: State<'_, Arc<RealFs>>,
    path: String,
    resize: Option<u32>,
    rotate: Option<u16>,
) -> Result<ViewItem, NkError> {
    let source = PathBuf::from(&path);
    let input = fs
        .inner()
        .as_ref()
        .read_bytes(&source, MAX_INPUT_BYTES as u64)?;
    let mut opts = ViewOptions::default();
    if let Some(r) = resize {
        opts.max_side = r;
    }
    if let Some(r) = rotate {
        opts.rotate = r;
    }
    let result: ViewResult = view::render(&input, &opts)?;
    Ok(ViewItem {
        source: source.to_string_lossy().into_owned(),
        format: result.format,
        source_width: result.source_width,
        source_height: result.source_height,
        width: result.width,
        height: result.height,
        pixels: result.pixels,
        scaled: result.scaled,
        rotate: result.rotate,
        bytes: result.bytes.len(),
    })
}

/// `cmd_image_batch`（T-M4-04）：一次跑一批，幂等可续跑。
///
/// `ops` 支持三种形状：
/// `{"kind":"convert","format":"png"}` / `{"kind":"compress","quality":80}` /
/// `{"kind":"resize","maxSide":1024}`。
///
/// 进度目前只在返回报告里体现；事件推送（`listen("image://batch-progress")`）等契约
/// 定义频道后接上，此处不私自发事件。
#[tauri::command]
pub fn cmd_image_batch(
    fs: State<'_, Arc<RealFs>>,
    files: Vec<String>,
    ops: Value,
) -> Result<BatchReport, NkError> {
    let operation = parse_operation(&ops)?;
    let targets: Vec<PathBuf> = files.into_iter().map(PathBuf::from).collect();
    batch::run(
        fs.inner().as_ref(),
        &targets,
        &operation,
        &|| false,
        &mut |_| {},
    )
}

fn parse_operation(ops: &Value) -> Result<Operation, NkError> {
    let kind = ops
        .get("kind")
        .or_else(|| ops.get("action"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_ascii_lowercase();
    match kind.as_str() {
        "convert" => {
            let format = ops
                .get("format")
                .and_then(Value::as_str)
                .ok_or_else(|| novakit_image::invalid_input("convert 需要 format"))?;
            Ok(Operation::Convert {
                format: format.to_string(),
            })
        }
        "compress" => {
            let quality = ops
                .get("quality")
                .and_then(Value::as_u64)
                .unwrap_or(u64::from(compress::DEFAULT_QUALITY));
            let quality = u8::try_from(quality)
                .map_err(|_| novakit_image::invalid_input("quality 超出 0…255"))?;
            Ok(Operation::Compress { quality })
        }
        "resize" | "view" => {
            let max_side = ops
                .get("maxSide")
                .or_else(|| ops.get("max_side"))
                .and_then(Value::as_u64)
                .unwrap_or(u64::from(view::DEFAULT_MAX_SIDE));
            let max_side = u32::try_from(max_side)
                .map_err(|_| novakit_image::invalid_input("maxSide 超出 u32"))?;
            Ok(Operation::Resize { max_side })
        }
        other => Err(novakit_image::invalid_input(format!(
            "未知批量操作：{other}（可选 convert/compress/resize）"
        ))),
    }
}

/// 同目录、同主名、换扩展名；撞名或与源同名时补 `-converted[-N]`，**绝不覆盖已存在的文件**。
fn target_path(source: &Path, target: Format) -> PathBuf {
    let parent = source.parent().map_or_else(PathBuf::new, Path::to_path_buf);
    let stem = source
        .file_stem()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "image".to_string());
    let extension = target.extension();
    let direct = parent.join(format!("{stem}.{extension}"));
    if direct != source && !direct.exists() {
        return direct;
    }
    for index in 0..1000 {
        let candidate = if index == 0 {
            parent.join(format!("{stem}-converted.{extension}"))
        } else {
            parent.join(format!("{stem}-converted-{index}.{extension}"))
        };
        if candidate != source && !candidate.exists() {
            return candidate;
        }
    }
    parent.join(format!(
        "{stem}-converted-{}.{}",
        std::process::id(),
        extension
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_target_path_switches_extension_and_never_overwrites() {
        let dir = std::env::temp_dir().join(format!("novakit-convert-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("建临时目录");
        let source = dir.join("photo.png");
        std::fs::write(&source, b"x").expect("写源");

        let jpg = target_path(&source, Format::Jpeg);
        assert_eq!(jpg.file_name().unwrap(), "photo.jpg");
        assert!(!jpg.exists());

        // 同名 png→png：不能原地覆盖，必须换名
        let same = target_path(&source, Format::Png);
        assert_ne!(same, source);
        assert_eq!(same.file_name().unwrap(), "photo-converted.png");

        std::fs::write(dir.join("photo.jpg"), b"y").expect("占位");
        let bumped = target_path(&source, Format::Jpeg);
        assert_eq!(bumped.file_name().unwrap(), "photo-converted.jpg");

        std::fs::remove_dir_all(&dir).ok();
    }
}
