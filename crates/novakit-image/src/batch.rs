// SPDX-License-Identifier: Apache-2.0

//! `batch.rs`（T-M4-04）：批量处理，**可中断、可续跑、不重复处理**。
//!
//! 续跑靠的是幂等输出：每条的目标文件名由「源名 + 操作标签」唯一确定，不掺随机数、
//! 不掺时间戳。于是「目标已存在」就等于「这条以前做完过」，直接记 `Skipped` 跳过——
//! 崩溃后重跑不会把同一条处理两遍，也不会产出两套文件。

use crate::Result;
use crate::{compress, convert, view};
use novakit_core::fs::safe_fs::SafeFs;
use serde::Serialize;
use std::path::{Path, PathBuf};

/// 一次批量最多处理的条目数。
pub const MAX_ITEMS: usize = 10_000;
/// 读文件的字节上限。
pub const MAX_INPUT_BYTES: u64 = 512 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Operation {
    Convert { format: String },
    Compress { quality: u8 },
    Resize { max_side: u32 },
}

impl Operation {
    /// 输出文件名的标签。
    #[must_use]
    pub fn tag(&self) -> &'static str {
        match self {
            Self::Convert { .. } => "conv",
            Self::Compress { .. } => "cmp",
            Self::Resize { .. } => "view",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemStatus {
    /// 本次真的处理了。
    Done,
    /// 目标已存在，上一轮做过，本次跳过。
    Skipped,
    /// 这一条失败，其余继续。
    Failed,
    /// 队列被中断，这条没轮到。
    Pending,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BatchItem {
    pub source: String,
    pub target: String,
    pub status: ItemStatus,
    pub bytes_in: usize,
    pub bytes_out: usize,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BatchProgress {
    pub index: usize,
    pub total: usize,
    pub source: String,
    pub status: ItemStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BatchReport {
    pub items: Vec<BatchItem>,
    pub total: usize,
    pub done: usize,
    pub skipped: usize,
    pub failed: usize,
    pub pending: usize,
    /// 被 `cancel` 叫停，剩余条目状态为 `Pending`；再跑一次即可续上。
    pub interrupted: bool,
}

/// 跑一批。`cancel` 在每条开始前被询问；`progress` 在每条结束后回调一次。
pub fn run(
    fs: &dyn SafeFs,
    items: &[PathBuf],
    operation: &Operation,
    cancel: &dyn Fn() -> bool,
    progress: &mut dyn FnMut(BatchProgress),
) -> Result<BatchReport> {
    if items.is_empty() {
        return Err(crate::invalid_input("没有要处理的文件"));
    }
    if items.len() > MAX_ITEMS {
        return Err(crate::invalid_input(format!(
            "一次最多 {MAX_ITEMS} 条，收到 {}",
            items.len()
        )));
    }

    let total = items.len();
    let mut results = Vec::with_capacity(total);
    let mut interrupted = false;

    for (index, source) in items.iter().enumerate() {
        if interrupted || cancel() {
            interrupted = true;
            results.push(BatchItem {
                source: source.to_string_lossy().into_owned(),
                target: output_path(source, operation)
                    .to_string_lossy()
                    .into_owned(),
                status: ItemStatus::Pending,
                bytes_in: 0,
                bytes_out: 0,
                note: String::new(),
            });
            progress(BatchProgress {
                index,
                total,
                source: source.to_string_lossy().into_owned(),
                status: ItemStatus::Pending,
            });
            continue;
        }
        let item = process(fs, source, operation);
        progress(BatchProgress {
            index,
            total,
            source: item.source.clone(),
            status: item.status,
        });
        results.push(item);
    }

    Ok(summarize(results, total, interrupted))
}

/// 处理单条：先看目标是否已存在（幂等），再执行、再落盘。
fn process(fs: &dyn SafeFs, source: &Path, operation: &Operation) -> BatchItem {
    let target = output_path(source, operation);
    let mut item = BatchItem {
        source: source.to_string_lossy().into_owned(),
        target: target.to_string_lossy().into_owned(),
        status: ItemStatus::Pending,
        bytes_in: 0,
        bytes_out: 0,
        note: String::new(),
    };
    if matches!(fs.exists(&target), Ok(true)) {
        item.status = ItemStatus::Skipped;
        item.note = "目标已存在，跳过（上一轮已完成）".to_string();
        return item;
    }

    match apply(fs, source, &target, operation) {
        Ok((bytes_in, bytes_out)) => {
            item.status = ItemStatus::Done;
            item.bytes_in = bytes_in;
            item.bytes_out = bytes_out;
        }
        Err(error) => {
            item.status = ItemStatus::Failed;
            item.note = format!("{} {}", error.code, error.message);
        }
    }
    item
}

fn apply(
    fs: &dyn SafeFs,
    source: &Path,
    target: &Path,
    operation: &Operation,
) -> Result<(usize, usize)> {
    let input = fs.read_bytes(source, MAX_INPUT_BYTES)?;
    let bytes_in = input.len();
    let output = match operation {
        Operation::Convert { format } => {
            let format = convert::Format::parse(format)?;
            convert::convert(&input, &convert::ConvertOptions::new(format))?.bytes
        }
        Operation::Compress { quality } => compress::compress(&input, *quality)?.bytes,
        Operation::Resize { max_side } => {
            view::render(&input, &view::ViewOptions::new(*max_side, 0))?.bytes
        }
    };
    let bytes_out = output.len();
    fs.write_atomic(target, &output)?;
    Ok((bytes_in, bytes_out))
}

/// `{stem}-{tag}.{ext}`：同一个源 + 同一个操作永远得到同一个名字。
#[must_use]
pub fn output_path(source: &Path, operation: &Operation) -> PathBuf {
    let parent = source.parent().map_or_else(PathBuf::new, Path::to_path_buf);
    let stem = source
        .file_stem()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "image".to_string());
    let extension = match operation {
        Operation::Convert { format } => convert::Format::parse(format)
            .map(|f| f.extension().to_string())
            .unwrap_or_else(|_| "png".to_string()),
        _ => source
            .extension()
            .map(|ext| ext.to_string_lossy().into_owned())
            .unwrap_or_else(|| "png".to_string()),
    };
    parent.join(format!("{stem}-{}.{extension}", operation.tag()))
}

fn summarize(items: Vec<BatchItem>, total: usize, interrupted: bool) -> BatchReport {
    let count = |status: ItemStatus| items.iter().filter(|item| item.status == status).count();
    BatchReport {
        done: count(ItemStatus::Done),
        skipped: count(ItemStatus::Skipped),
        failed: count(ItemStatus::Failed),
        pending: count(ItemStatus::Pending),
        items,
        total,
        interrupted,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, RgbImage};
    use novakit_core::fs::safe_fs::RealFs;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    fn workspace() -> (RealFs, PathBuf) {
        static SEQ: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "novakit-batch-{}-{}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&dir).expect("建目录");
        let fs = RealFs::new(
            dir.clone(),
            dir.join(".tmp"),
            dir.join(".trash"),
            64 * 1024 * 1024,
        );
        (fs, dir)
    }

    fn png(path: &Path, width: u32, height: u32) {
        let image: RgbImage = ImageBuffer::from_fn(width, height, |x, y| {
            image::Rgb([(x % 251) as u8, (y % 251) as u8, 90])
        });
        let bytes = crate::resize::encode(
            &image::DynamicImage::ImageRgb8(image),
            crate::resize::Output::Png,
        )
        .expect("编码");
        std::fs::write(path, bytes).expect("写源");
    }

    #[test]
    fn test_batch_done_then_rerun_skips_everything() {
        let (fs, dir) = workspace();
        let sources: Vec<PathBuf> = (0..3)
            .map(|index| {
                let path = dir.join(format!("img{index}.png"));
                png(&path, 40, 20);
                path
            })
            .collect();
        let operation = Operation::Convert {
            format: "png".to_string(),
        };

        let mut seen = Vec::new();
        let mut progress = |p: BatchProgress| seen.push((p.index, p.status));
        let first = run(&fs, &sources, &operation, &|| false, &mut progress).expect("首跑");
        assert_eq!(first.done, 3);
        assert_eq!(first.skipped, 0);
        assert!(!first.interrupted);
        assert_eq!(seen.len(), 3, "每条都要回调一次进度");
        for item in &first.items {
            assert_eq!(item.status, ItemStatus::Done);
            assert!(Path::new(&item.target).exists(), "{} 应落盘", item.target);
        }

        let second = run(&fs, &sources, &operation, &|| false, &mut |_| {}).expect("重跑");
        assert_eq!(second.done, 0, "重跑不能再处理一遍");
        assert_eq!(second.skipped, 3);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn test_batch_cancel_midway_then_resume() {
        let (fs, dir) = workspace();
        let sources: Vec<PathBuf> = (0..3)
            .map(|index| {
                let path = dir.join(format!("c{index}.png"));
                png(&path, 20, 20);
                path
            })
            .collect();
        let operation = Operation::Resize { max_side: 16 };
        let stop = Arc::new(AtomicBool::new(false));
        let calls = Arc::new(AtomicUsize::new(0));
        let stop_ref = Arc::clone(&stop);
        let calls_ref = Arc::clone(&calls);
        let cancel = move || {
            let n = calls_ref.fetch_add(1, Ordering::SeqCst);
            if n >= 1 {
                stop_ref.store(true, Ordering::SeqCst);
            }
            stop_ref.load(Ordering::SeqCst)
        };

        let first = run(&fs, &sources, &operation, &cancel, &mut |_| {}).expect("中断跑");
        assert!(first.interrupted, "必须报告被中断");
        assert_eq!(first.done, 1);
        assert_eq!(first.pending, 2);

        let resumed = run(&fs, &sources, &operation, &|| false, &mut |_| {}).expect("续跑");
        assert!(!resumed.interrupted);
        assert_eq!(resumed.skipped, 1, "已做过的那条要跳过");
        assert_eq!(resumed.done, 2, "剩下的补齐");
        assert_eq!(resumed.items.len(), 3);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn test_batch_failure_does_not_stop_the_rest() {
        let (fs, dir) = workspace();
        let good = dir.join("good.png");
        png(&good, 8, 8);
        let bad = dir.join("bad.png");
        std::fs::write(&bad, b"not an image").expect("写坏文件");

        let report = run(
            &fs,
            &[bad.clone(), good.clone()],
            &Operation::Compress { quality: 80 },
            &|| false,
            &mut |_| {},
        )
        .expect("整批不因单条失败而报错");
        assert_eq!(report.failed, 1);
        assert_eq!(report.done, 1);
        let failed = report
            .items
            .iter()
            .find(|i| i.status == ItemStatus::Failed)
            .expect("有失败项");
        assert!(failed.note.contains("1001"), "note={}", failed.note);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn test_output_path_is_stable_and_operation_specific() {
        let source = PathBuf::from("/tmp/a/b/photo.png");
        let conv = Operation::Convert {
            format: "jpg".to_string(),
        };
        assert_eq!(
            output_path(&source, &conv),
            PathBuf::from("/tmp/a/b/photo-conv.jpg")
        );
        assert_eq!(output_path(&source, &conv), output_path(&source, &conv));
        assert_eq!(
            output_path(&source, &Operation::Compress { quality: 80 }),
            PathBuf::from("/tmp/a/b/photo-cmp.png")
        );
    }

    #[test]
    fn test_empty_and_oversized_batch_are_1001() {
        let (fs, dir) = workspace();
        assert_eq!(
            run(
                &fs,
                &[],
                &Operation::Compress { quality: 80 },
                &|| false,
                &mut |_| {}
            )
            .unwrap_err()
            .code,
            1001
        );
        let many: Vec<PathBuf> = (0..MAX_ITEMS + 1)
            .map(|i| dir.join(format!("{i}.png")))
            .collect();
        let err = run(
            &fs,
            &many,
            &Operation::Compress { quality: 80 },
            &|| false,
            &mut |_| {},
        )
        .unwrap_err();
        assert_eq!(err.code, 1001);
        std::fs::remove_dir_all(&dir).ok();
    }
}
