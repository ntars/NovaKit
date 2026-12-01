// SPDX-License-Identifier: Apache-2.0

//! `split.rs`（T-M3-06）：分卷与合并。
//!
//! 硬约束（手册 §4.5）：**分卷合并后必须与原文件逐字节一致**——测试里用 blake3 双向比对。
//! 分卷写入走 `SafeFs::write_atomic`，合并走 `SafeFs::concat`（流式，不整入内存）。

use novakit_core::fs::safe_fs::SafeFs;
use serde::Serialize;
use std::path::{Path, PathBuf};

use crate::Result;
use crate::hash::{self, Algorithm};

/// 单卷最小 1 KiB；再小只是碎片，没有意义。
pub const MIN_PART_BYTES: u64 = 1024;
/// 单卷最大 64 MiB：分卷在内存里攒够一整卷才落盘，超过就是设计错误。
pub const MAX_PART_BYTES: u64 = 64 * 1024 * 1024;
/// 读取源文件的分块大小。
pub const IO_CHUNK: usize = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SplitPart {
    pub path: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SplitReport {
    pub parts: Vec<SplitPart>,
    pub source_hash: String,
    pub total_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MergeReport {
    pub target: String,
    pub bytes: u64,
    pub merged_hash: String,
}

/// 按 `part_bytes` 切卷，卷名 `{stem}.part{序号:03}`，落在 `out_dir`。
pub fn split(fs: &dyn SafeFs, path: &Path, part_bytes: u64, out_dir: &Path) -> Result<SplitReport> {
    if !(MIN_PART_BYTES..=MAX_PART_BYTES).contains(&part_bytes) {
        return Err(crate::invalid_input(format!(
            "单卷大小必须在 {MIN_PART_BYTES}…{MAX_PART_BYTES} 字节之间，收到 {part_bytes}"
        )));
    }
    let stem = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .ok_or_else(|| crate::invalid_input(format!("没有文件名：{}", path.display())))?;

    let mut parts: Vec<SplitPart> = Vec::new();
    let mut buffer: Vec<u8> = Vec::with_capacity(usize::try_from(part_bytes).unwrap_or(0));
    let mut index = 0u32;

    let total_bytes = fs.read_stream(path, IO_CHUNK, &mut |chunk| {
        buffer.extend_from_slice(chunk);
        while u64::try_from(buffer.len()).unwrap_or(0) >= part_bytes {
            let take = usize::try_from(part_bytes).unwrap_or(buffer.len());
            let piece: Vec<u8> = buffer.drain(..take).collect();
            index = index.saturating_add(1);
            let part_path = out_dir.join(format!("{stem}.part{index:03}"));
            fs.write_atomic(&part_path, &piece)?;
            parts.push(SplitPart {
                path: part_path.to_string_lossy().into_owned(),
                bytes: u64::try_from(piece.len()).unwrap_or(0),
            });
        }
        Ok(())
    })?;

    if !buffer.is_empty() {
        index = index.saturating_add(1);
        let part_path = out_dir.join(format!("{stem}.part{index:03}"));
        fs.write_atomic(&part_path, &buffer)?;
        parts.push(SplitPart {
            path: part_path.to_string_lossy().into_owned(),
            bytes: u64::try_from(buffer.len()).unwrap_or(0),
        });
    }

    let source_hash = hash::hash_file(fs, path, Algorithm::Blake3)?.hex;
    Ok(SplitReport {
        parts,
        source_hash,
        total_bytes,
    })
}

/// 按给定顺序合并；顺序错就是错，不替调用方排序。
pub fn merge(fs: &dyn SafeFs, parts: &[PathBuf], target: &Path) -> Result<MergeReport> {
    if parts.is_empty() {
        return Err(crate::invalid_input("没有可合并的分卷".to_string()));
    }
    let bytes = fs.concat(parts, target)?;
    let merged_hash = hash::hash_file(fs, target, Algorithm::Blake3)?.hex;
    Ok(MergeReport {
        target: target.to_string_lossy().into_owned(),
        bytes,
        merged_hash,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use novakit_core::fs::safe_fs::RealFs;
    use std::fs;

    fn sandbox(name: &str) -> (PathBuf, RealFs) {
        let dir = std::env::temp_dir().join(format!("novakit-split-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("out")).expect("建目录");
        let fs = RealFs::new(
            dir.clone(),
            dir.join("tmp"),
            dir.join("trash"),
            8 * 1024 * 1024,
        );
        (dir, fs)
    }

    #[test]
    fn test_split_then_merge_restores_hash() {
        let (dir, fs) = sandbox("roundtrip");
        let payload: Vec<u8> = (0..10_000u32).map(|index| (index % 251) as u8).collect();
        fs::write(dir.join("data.bin"), &payload).expect("写夹具");

        let report = split(&fs, &dir.join("data.bin"), 4096, &dir.join("out")).expect("能分卷");
        assert_eq!(
            report.parts.len(),
            3,
            "10000 字节按 4096 切是 4096/4096/1808"
        );
        assert_eq!(report.total_bytes, 10_000);
        assert_eq!(report.source_hash.len(), 64);

        let parts: Vec<PathBuf> = report
            .parts
            .iter()
            .map(|part| PathBuf::from(&part.path))
            .collect();
        let merged = merge(&fs, &parts, &dir.join("rebuilt.bin")).expect("能合并");
        assert_eq!(merged.bytes, 10_000);
        assert_eq!(
            merged.merged_hash, report.source_hash,
            "合并后哈希必须与源文件一致"
        );
        assert_eq!(fs::read(dir.join("rebuilt.bin")).expect("读回"), payload);
    }

    #[test]
    fn test_part_size_out_of_range_is_1001() {
        let (dir, fs) = sandbox("range");
        fs::write(dir.join("a.bin"), b"x").expect("写");
        for bad in [0u64, 512, MAX_PART_BYTES + 1] {
            let err = split(&fs, &dir.join("a.bin"), bad, &dir.join("out")).unwrap_err();
            assert_eq!(err.code, 1001, "part_bytes={bad}");
        }
    }

    #[test]
    fn test_exact_multiple_does_not_add_empty_part() {
        let (dir, fs) = sandbox("exact");
        fs::write(dir.join("a.bin"), vec![7u8; 2048]).expect("写");
        let report = split(&fs, &dir.join("a.bin"), 1024, &dir.join("out")).expect("能分卷");
        assert_eq!(report.parts.len(), 2);
        assert!(report.parts.iter().all(|part| part.bytes == 1024));
    }

    #[test]
    fn test_empty_source_produces_no_parts() {
        let (dir, fs) = sandbox("empty");
        fs::write(dir.join("empty.bin"), b"").expect("写");
        let report = split(&fs, &dir.join("empty.bin"), 1024, &dir.join("out")).expect("能分卷");
        assert!(report.parts.is_empty());
        assert_eq!(report.total_bytes, 0);
    }

    #[test]
    fn test_merge_without_parts_is_1001() {
        let (dir, fs) = sandbox("nomerge");
        let err = merge(&fs, &[], &dir.join("x.bin")).unwrap_err();
        assert_eq!(err.code, 1001);
    }
}
