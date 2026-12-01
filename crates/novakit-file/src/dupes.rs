// SPDX-License-Identifier: Apache-2.0

//! `dupes.rs`（T-M3-02）：三阶段重复文件查找——大小分组 → 前 4KB 指纹 → 全文件 blake3。
//!
//! 只输出分组，**绝不自动删除**（R-NOVA-10）：删哪个、删不删都由人决定。
//! 遍历不跟随软链、有深度上限，避免环与失控。

use novakit_core::fs::safe_fs::SafeFs;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::Result;

/// 第二阶段取样的字节数。
pub const PREFIX_BYTES: usize = 4096;
/// 流式哈希的分块大小。
pub const CHUNK_BYTES: usize = 64 * 1024;
/// 遍历深度上限（与 T-M3-05 的搜索一致）。
pub const DEFAULT_MAX_DEPTH: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DupGroup {
    pub size: u64,
    pub hash: String,
    pub files: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DupReport {
    pub groups: Vec<DupGroup>,
    /// 实际参与比对的文件数。
    pub scanned: usize,
    /// 每组只留一份时能省下的字节数。
    pub wasted_bytes: u64,
}

/// 三阶段查重；`max_depth` 传 `DEFAULT_MAX_DEPTH`。
pub fn find(fs: &dyn SafeFs, roots: &[PathBuf], max_depth: usize) -> Result<DupReport> {
    let mut paths = Vec::new();
    for root in roots {
        walk(root, max_depth, 0, &mut paths);
    }
    let scanned = paths.len();

    let same_size = group_by_size(&paths);
    let same_prefix = refine_by_prefix(fs, same_size)?;
    let groups = refine_by_full(fs, same_prefix)?;

    let wasted_bytes = groups
        .iter()
        .map(|group| {
            group
                .size
                .saturating_mul(u64::try_from(group.files.len().saturating_sub(1)).unwrap_or(0))
        })
        .sum();

    Ok(DupReport {
        groups,
        scanned,
        wasted_bytes,
    })
}

fn walk(dir: &Path, max_depth: usize, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > max_depth {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_symlink() {
            continue;
        }
        if kind.is_dir() {
            walk(&entry.path(), max_depth, depth + 1, out);
        } else if kind.is_file() {
            out.push(entry.path());
        }
    }
}

fn group_by_size(paths: &[PathBuf]) -> Vec<Vec<PathBuf>> {
    let mut buckets: BTreeMap<u64, Vec<PathBuf>> = BTreeMap::new();
    for path in paths {
        let Ok(meta) = std::fs::symlink_metadata(path) else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        buckets.entry(meta.len()).or_default().push(path.clone());
    }
    buckets
        .into_values()
        .filter(|group| group.len() > 1)
        .collect()
}

fn refine_by_prefix(fs: &dyn SafeFs, groups: Vec<Vec<PathBuf>>) -> Result<Vec<Vec<PathBuf>>> {
    let mut out = Vec::new();
    for group in groups {
        let mut buckets: BTreeMap<Vec<u8>, Vec<PathBuf>> = BTreeMap::new();
        for path in group {
            let prefix = fs.read_prefix(&path, PREFIX_BYTES)?;
            buckets.entry(prefix).or_default().push(path);
        }
        out.extend(buckets.into_values().filter(|bucket| bucket.len() > 1));
    }
    Ok(out)
}

fn refine_by_full(fs: &dyn SafeFs, groups: Vec<Vec<PathBuf>>) -> Result<Vec<DupGroup>> {
    let mut out = Vec::new();
    for group in groups {
        let mut buckets: BTreeMap<String, Vec<PathBuf>> = BTreeMap::new();
        for path in group {
            let hash = full_hash(fs, &path)?;
            buckets.entry(hash).or_default().push(path);
        }
        for (hash, files) in buckets {
            if files.len() < 2 {
                continue;
            }
            let size = files
                .first()
                .and_then(|path| std::fs::metadata(path).ok())
                .map_or(0, |meta| meta.len());
            out.push(DupGroup {
                size,
                hash,
                files: files
                    .iter()
                    .map(|path| path.to_string_lossy().into_owned())
                    .collect(),
            });
        }
    }
    Ok(out)
}

fn full_hash(fs: &dyn SafeFs, path: &Path) -> Result<String> {
    let mut hasher = blake3::Hasher::new();
    fs.read_stream(path, CHUNK_BYTES, &mut |chunk| {
        hasher.update(chunk);
        Ok(())
    })?;
    Ok(hasher.finalize().to_hex().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use novakit_core::fs::safe_fs::RealFs;
    use std::fs;

    fn sandbox(name: &str) -> (PathBuf, RealFs) {
        let dir = std::env::temp_dir().join(format!("novakit-dupes-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("建临时目录");
        let fs = RealFs::new(dir.clone(), dir.join("tmp"), dir.join("trash"), 1024 * 1024);
        (dir, fs)
    }

    #[test]
    fn test_two_identical_files_form_one_group() {
        let (dir, fs) = sandbox("same");
        fs::write(dir.join("a.txt"), b"hello nova").expect("写");
        fs::write(dir.join("b.txt"), b"hello nova").expect("写");
        fs::write(dir.join("c.txt"), b"other").expect("写");

        let report = find(&fs, std::slice::from_ref(&dir), DEFAULT_MAX_DEPTH).expect("能查");
        assert_eq!(report.scanned, 3);
        assert_eq!(report.groups.len(), 1, "{:?}", report.groups);
        let group = &report.groups[0];
        assert_eq!(group.files.len(), 2);
        assert_eq!(group.size, 10);
        assert_eq!(report.wasted_bytes, 10);
        assert_eq!(group.hash.len(), 64, "blake3 hex 是 64 位");
    }

    #[test]
    fn test_same_size_same_prefix_but_different_tail_is_not_duplicate() {
        let (dir, fs) = sandbox("tail");
        let mut first = vec![b'a'; PREFIX_BYTES + 10];
        let mut second = first.clone();
        if let Some(last) = second.last_mut() {
            *last = b'b';
        }
        first.truncate(PREFIX_BYTES + 10);
        fs::write(dir.join("a.bin"), &first).expect("写");
        fs::write(dir.join("b.bin"), &second).expect("写");

        let report = find(&fs, &[dir], DEFAULT_MAX_DEPTH).expect("能查");
        assert!(
            report.groups.is_empty(),
            "前 4KB 相同但尾部不同，不能算重复：{:?}",
            report.groups
        );
    }

    #[test]
    fn test_different_size_is_filtered_at_stage_one() {
        let (dir, fs) = sandbox("size");
        fs::write(dir.join("a.txt"), b"abc").expect("写");
        fs::write(dir.join("b.txt"), b"abcabc").expect("写");

        let report = find(&fs, &[dir], DEFAULT_MAX_DEPTH).expect("能查");
        assert!(report.groups.is_empty());
    }

    #[test]
    fn test_symlinks_are_not_followed() {
        let (dir, fs) = sandbox("symlink");
        fs::write(dir.join("a.txt"), b"loop").expect("写");
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&dir, dir.join("self")).expect("建软链");
        }
        let report = find(&fs, std::slice::from_ref(&dir), DEFAULT_MAX_DEPTH).expect("能查");
        assert_eq!(report.scanned, 1, "软链不能进遍历");
        assert!(report.groups.is_empty());
    }

    #[test]
    fn test_depth_limit_stops_walking() {
        let (dir, fs) = sandbox("depth");
        let deep = dir.join("a").join("b");
        fs::create_dir_all(&deep).expect("建深层目录");
        fs::write(deep.join("x.txt"), b"deep").expect("写");
        fs::write(deep.join("y.txt"), b"deep").expect("写");

        let shallow = find(&fs, std::slice::from_ref(&dir), 0).expect("能查");
        assert_eq!(shallow.scanned, 0, "深度 0 只该看根目录");

        let deep_scan = find(&fs, &[dir], 4).expect("能查");
        assert_eq!(deep_scan.scanned, 2);
        assert_eq!(deep_scan.groups.len(), 1);
    }
}
