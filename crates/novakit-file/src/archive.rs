// SPDX-License-Identifier: Apache-2.0

//! `archive.rs`（T-M3-10）：压缩与归档预览。
//!
//! 边界（手册 18.2）：**外部程序只经 `Runner`**，参数数组不经 shell；没有 7z 时明确报错，
//! 不偷偷降级到 `tar`（不同格式的语义差异会咬人）。
//!
//! 7z 的参数约定：`7z a -tzip -y -bd -- ARCHIVE FILES…`，`--` 之后全是文件名，
//! 文件名以 `-` 开头也不会被当成开关。

use novakit_core::error::NkError;
use novakit_core::proc::runner::{ProcOutput, Runner, which};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::Result;

/// 压缩/列表的默认超时。
pub const ARCHIVE_TIMEOUT: Duration = Duration::from_secs(120);
/// 归档列表最多解析这么多条目。
pub const MAX_ENTRIES: usize = 20_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ArchiveEntry {
    pub path: String,
    pub size: u64,
    pub is_dir: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ArchiveReport {
    pub archive: String,
    pub bytes: u64,
    pub entries: usize,
}

/// 7z 可执行文件位置（本机 `/opt/homebrew/bin/7z`）。
pub fn detect() -> Result<PathBuf> {
    for name in ["7z", "7zz", "7za"] {
        if let Some(path) = which(name) {
            return Ok(path);
        }
    }
    Err(crate::invalid_input(
        "未找到 7z/7zz/7za：归档功能依赖外部 7z，请先安装".to_string(),
    ))
}

/// 把 `files` 打进 `archive`（已存在则覆盖，`-y`）。
pub fn compress(runner: &dyn Runner, archive: &Path, files: &[PathBuf]) -> Result<ArchiveReport> {
    if files.is_empty() {
        return Err(crate::invalid_input("没有要归档的文件".to_string()));
    }
    let bin = detect()?;
    let mut args: Vec<String> = ["a", "-tzip", "-y", "-bd", "--"]
        .iter()
        .map(|item| (*item).to_string())
        .collect();
    args.push(archive.to_string_lossy().into_owned());
    for file in files {
        args.push(file.to_string_lossy().into_owned());
    }
    let output = runner.run(&bin, &args, ARCHIVE_TIMEOUT, 1024 * 1024)?;
    ensure_ok("压缩", &output)?;

    let bytes = std::fs::metadata(archive).map_or(0, |meta| meta.len());
    let entries = self::entries(runner, archive)?.len();
    Ok(ArchiveReport {
        archive: archive.to_string_lossy().into_owned(),
        bytes,
        entries,
    })
}

/// 列出归档内容（`7z l -slt` 的 `Path` / `Size` / `Attributes`）。
pub fn entries(runner: &dyn Runner, archive: &Path) -> Result<Vec<ArchiveEntry>> {
    if !archive.is_file() {
        return Err(crate::not_found(archive.to_string_lossy().into_owned()));
    }
    let bin = detect()?;
    let args: Vec<String> = ["l", "-slt", "-bd", "--", &archive.to_string_lossy()]
        .iter()
        .map(|item| (*item).to_string())
        .collect();
    let output = runner.run(&bin, &args, ARCHIVE_TIMEOUT, 8 * 1024 * 1024)?;
    ensure_ok("读取归档", &output)?;
    let mut list = parse_slt(&output.stdout);
    // `7z l -slt` 会把归档自身列为第一条；按绝对路径剔除。
    if let Ok(target) = std::fs::canonicalize(archive) {
        list.retain(|entry| std::fs::canonicalize(&entry.path).map_or(true, |path| path != target));
    }
    Ok(list)
}

fn parse_slt(stdout: &str) -> Vec<ArchiveEntry> {
    let mut list = Vec::new();
    let mut path: Option<String> = None;
    let mut size = 0u64;
    let mut is_dir = false;
    let mut pending = false;

    for line in stdout.lines() {
        if let Some(rest) = line.strip_prefix("Path = ") {
            if pending && let Some(entry) = take(&mut path, &mut size, &mut is_dir) {
                list.push(entry);
            }
            path = Some(rest.to_string());
            pending = true;
        } else if let Some(rest) = line.strip_prefix("Size = ") {
            size = rest.trim().parse().unwrap_or(0);
        } else if let Some(rest) = line.strip_prefix("Attributes = ") {
            // `7z l -slt` 用 `D....` 表示目录。
            is_dir = rest.starts_with('D');
        }
        if list.len() >= MAX_ENTRIES {
            return list;
        }
    }
    if let Some(entry) = take(&mut path, &mut size, &mut is_dir) {
        list.push(entry);
    }
    list
}

/// 把累积的字段转成一条记录；没有 `Path` 时返回 `None`。
fn take(path: &mut Option<String>, size: &mut u64, is_dir: &mut bool) -> Option<ArchiveEntry> {
    let name = path.take()?;
    let entry = ArchiveEntry {
        path: name,
        size: *size,
        is_dir: *is_dir,
    };
    *size = 0;
    *is_dir = false;
    Some(entry)
}

fn ensure_ok(action: &str, output: &ProcOutput) -> Result<()> {
    if output.success() {
        return Ok(());
    }
    let tail: String = output.stderr.chars().take(300).collect();
    Err(NkError::new(4001).with_message(format!("{action}失败（{}）：{tail}", output.code)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use novakit_core::proc::runner::StdRunner;
    use std::fs;

    fn sandbox(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("novakit-archive-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("建临时目录");
        dir
    }

    #[test]
    fn test_compress_then_list_roundtrip() {
        if detect().is_err() {
            return; // 本机没有 7z 就跳过，不制造假绿
        }
        let dir = sandbox("zip");
        fs::write(dir.join("a.txt"), b"aaa").expect("写");
        fs::write(dir.join("b.txt"), b"bbbb").expect("写");
        let archive = dir.join("out.zip");
        let runner = StdRunner::default();

        let report =
            compress(&runner, &archive, &[dir.join("a.txt"), dir.join("b.txt")]).expect("能压缩");
        assert!(archive.is_file());
        assert_eq!(report.entries, 2, "{:?}", entries(&runner, &archive));

        let list = entries(&runner, &archive).expect("能列出");
        let names: Vec<&str> = list.iter().map(|entry| entry.path.as_str()).collect();
        assert!(
            names.iter().any(|name| name.ends_with("a.txt")),
            "{names:?}"
        );
        assert!(list.iter().any(|entry| entry.size == 4), "{list:?}");
    }

    #[test]
    fn test_parse_slt_reads_path_size_and_dir() {
        let sample = "\
Path = /tmp/x.zip
Size = 100
Attributes = A

Path = a.txt
Size = 3
Attributes = A

Path = sub
Size = 0
Attributes = D
";
        let list = parse_slt(sample);
        assert_eq!(list.len(), 3);
        assert_eq!(list[1].path, "a.txt");
        assert_eq!(list[1].size, 3);
        assert!(list[2].is_dir);
    }

    #[test]
    fn test_empty_file_list_is_1001() {
        let runner = StdRunner::default();
        let err = compress(&runner, Path::new("/tmp/nope.zip"), &[]).unwrap_err();
        assert_eq!(err.code, 1001);
    }

    #[test]
    fn test_missing_archive_is_1003() {
        let runner = StdRunner::default();
        let err = entries(&runner, Path::new("/tmp/definitely-missing-novakit.zip")).unwrap_err();
        assert_eq!(err.code, 1003);
    }
}
