// SPDX-License-Identifier: Apache-2.0

//! `disk.rs`（T-M3-07）：目录占用分析。
//!
//! 设计取舍：
//! - **一级子目录并行**：每个子目录一个线程（`std::thread::scope`），不引 rayon；
//! - **早剪枝**：深度到顶就不再 `read_dir`；
//! - **软链不跟随**：否则会重复计算或陷环；
//! - 只读元数据，不读文件内容——大目录也能秒回。

use serde::Serialize;
use std::path::{Path, PathBuf};

use crate::Result;

pub const DEFAULT_MAX_DEPTH: usize = 32;
pub const DEFAULT_TOP: usize = 20;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DiskEntry {
    pub path: String,
    pub name: String,
    pub bytes: u64,
    pub files: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DiskReport {
    pub root: String,
    pub entries: Vec<DiskEntry>,
    pub total_bytes: u64,
    pub total_files: u64,
    /// 无权限/竞态删掉的路径数，不中断统计。
    pub skipped: u64,
}

/// 统计 `root` 下各一级子目录的体积，按字节降序取前 `top` 条。
pub fn analyze(root: &Path, max_depth: usize, top: usize) -> Result<DiskReport> {
    let root_scan = scan_root(root)?;
    let (mut measured, thread_skipped) = measure_children(&root_scan.children, max_depth);
    measured.sort_by_key(|item| std::cmp::Reverse(item.1));

    let total_files = measured
        .iter()
        .fold(root_scan.files, |sum, item| sum.saturating_add(item.2));
    let skipped = root_scan
        .skipped
        .saturating_add(thread_skipped)
        .saturating_add(measured.iter().map(|item| item.3).sum::<u64>());

    let entries = measured
        .iter()
        .take(top.max(1))
        .map(|(path, bytes, files, _)| DiskEntry {
            path: path.to_string_lossy().into_owned(),
            name: path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default(),
            bytes: *bytes,
            files: *files,
        })
        .collect();

    Ok(DiskReport {
        root: root.to_string_lossy().into_owned(),
        entries,
        total_bytes: root_scan
            .bytes
            .saturating_add(measured.iter().map(|item| item.1).sum::<u64>()),
        total_files,
        skipped,
    })
}

struct RootScan {
    children: Vec<PathBuf>,
    bytes: u64,
    files: u64,
    skipped: u64,
}

fn scan_root(root: &Path) -> Result<RootScan> {
    if !root.is_dir() {
        return Err(crate::not_found(root.to_string_lossy().into_owned()));
    }
    let mut scan = RootScan {
        children: Vec::new(),
        bytes: 0,
        files: 0,
        skipped: 0,
    };
    let entries = std::fs::read_dir(root)
        .map_err(|_| crate::not_found(root.to_string_lossy().into_owned()))?;
    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else {
            scan.skipped = scan.skipped.saturating_add(1);
            continue;
        };
        if kind.is_symlink() {
            continue;
        }
        if kind.is_dir() {
            scan.children.push(entry.path());
        } else if kind.is_file() {
            scan.bytes = scan
                .bytes
                .saturating_add(entry.metadata().map_or(0, |meta| meta.len()));
            scan.files = scan.files.saturating_add(1);
        }
    }
    Ok(scan)
}

/// 每个一级子目录一个线程；返回 `(路径, 字节, 文件数, 跳过数)` 与线程异常数。
fn measure_children(
    children: &[PathBuf],
    max_depth: usize,
) -> (Vec<(PathBuf, u64, u64, u64)>, u64) {
    let mut measured = Vec::with_capacity(children.len());
    let mut skipped = 0u64;
    std::thread::scope(|scope| {
        let handles: Vec<_> = children
            .iter()
            .map(|child| {
                let path = child.clone();
                scope.spawn(move || {
                    let (bytes, files, bad) = measure(&path, max_depth, 1);
                    (path, bytes, files, bad)
                })
            })
            .collect();
        for handle in handles {
            match handle.join() {
                Ok(item) => measured.push(item),
                Err(_) => skipped = skipped.saturating_add(1),
            }
        }
    });
    (measured, skipped)
}

/// 返回 `(字节数, 文件数, 跳过数)`。
fn measure(dir: &Path, max_depth: usize, depth: usize) -> (u64, u64, u64) {
    if depth > max_depth {
        return (0, 0, 0);
    }
    let mut bytes = 0u64;
    let mut files = 0u64;
    let mut skipped = 0u64;
    let Ok(entries) = std::fs::read_dir(dir) else {
        return (0, 0, 1);
    };
    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else {
            skipped = skipped.saturating_add(1);
            continue;
        };
        if kind.is_symlink() {
            continue;
        }
        if kind.is_dir() {
            let (sub_bytes, sub_files, sub_skipped) = measure(&entry.path(), max_depth, depth + 1);
            bytes = bytes.saturating_add(sub_bytes);
            files = files.saturating_add(sub_files);
            skipped = skipped.saturating_add(sub_skipped);
        } else if kind.is_file() {
            bytes = bytes.saturating_add(entry.metadata().map_or(0, |meta| meta.len()));
            files = files.saturating_add(1);
        }
    }
    (bytes, files, skipped)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn sandbox(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("novakit-disk-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("建临时目录");
        dir
    }

    #[test]
    fn test_entries_sorted_by_size() {
        let root = sandbox("sort");
        fs::create_dir_all(root.join("big")).expect("建");
        fs::create_dir_all(root.join("small")).expect("建");
        fs::write(root.join("big/a.bin"), vec![0u8; 5000]).expect("写");
        fs::write(root.join("small/b.bin"), vec![0u8; 10]).expect("写");
        fs::write(root.join("loose.txt"), vec![0u8; 3]).expect("写");

        let report = analyze(&root, DEFAULT_MAX_DEPTH, DEFAULT_TOP).expect("能分析");
        assert_eq!(report.entries.len(), 2);
        assert_eq!(report.entries[0].name, "big");
        assert_eq!(report.entries[0].bytes, 5000);
        assert_eq!(report.entries[1].name, "small");
        assert_eq!(report.total_files, 3, "根目录松散文件也要计入");
        assert_eq!(report.total_bytes, 5013);
    }

    #[test]
    fn test_depth_limit_prunes() {
        let root = sandbox("depth");
        let deep = root.join("a").join("b").join("c");
        fs::create_dir_all(&deep).expect("建");
        fs::write(deep.join("deep.bin"), vec![0u8; 100]).expect("写");

        let shallow = analyze(&root, 0, DEFAULT_TOP).expect("能分析");
        assert_eq!(shallow.total_bytes, 0, "深度 0 不进入子目录");

        let full = analyze(&root, 8, DEFAULT_TOP).expect("能分析");
        assert_eq!(full.total_bytes, 100);
    }

    #[test]
    fn test_symlink_is_not_counted_twice() {
        let root = sandbox("symlink");
        fs::create_dir_all(root.join("real")).expect("建");
        fs::write(root.join("real/x.bin"), vec![0u8; 64]).expect("写");
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(root.join("real"), root.join("link")).expect("建软链");
        }
        let report = analyze(&root, DEFAULT_MAX_DEPTH, DEFAULT_TOP).expect("能分析");
        assert_eq!(report.total_bytes, 64);
        assert_eq!(report.entries.len(), 1);
        assert_eq!(report.entries[0].name, "real");
    }

    #[test]
    fn test_top_limits_entries() {
        let root = sandbox("top");
        for index in 0..5 {
            let dir = root.join(format!("d{index}"));
            fs::create_dir_all(&dir).expect("建");
            fs::write(dir.join("f.bin"), vec![0u8; 10 + index]).expect("写");
        }
        let report = analyze(&root, DEFAULT_MAX_DEPTH, 2).expect("能分析");
        assert_eq!(report.entries.len(), 2);
        assert_eq!(report.entries[0].name, "d4");
    }

    #[test]
    fn test_missing_root_is_1003() {
        let root = sandbox("missing");
        let err = analyze(&root.join("nope"), DEFAULT_MAX_DEPTH, DEFAULT_TOP).unwrap_err();
        assert_eq!(err.code, 1003);
    }
}
