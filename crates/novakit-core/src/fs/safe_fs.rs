// SPDX-License-Identifier: Apache-2.0

//! SafeFs：所有读盘/落盘都走 [`super::safe_path`] 的七步链（手册 18.4）。
//!
//! 附录 D 基线 trait，签名不许改名。`RealFs` 是唯一实现，三个根（工作根 / 临时根 / 废纸篓根）
//! 由调用方注入，core 不猜路径。

use super::safe_path::{Mode, check_segment, resolve_checked};
use crate::error::NkError;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub trait SafeFs: Send + Sync {
    fn read_bytes(&self, path: &Path, max_bytes: u64) -> Result<Vec<u8>, NkError>;
    fn write_atomic(&self, path: &Path, bytes: &[u8]) -> Result<(), NkError>;
    fn ensure_temp_dir(&self, prefix: &str) -> Result<PathBuf, NkError>;
    fn move_to_trash(&self, path: &Path) -> Result<(), NkError>;
}

pub struct RealFs {
    root: PathBuf,
    temp_root: PathBuf,
    trash_root: PathBuf,
    max_read_bytes: u64,
}

impl RealFs {
    #[must_use]
    pub fn new(
        root: PathBuf,
        temp_root: PathBuf,
        trash_root: PathBuf,
        max_read_bytes: u64,
    ) -> Self {
        Self {
            root,
            temp_root,
            trash_root,
            max_read_bytes,
        }
    }

    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    fn resolve(&self, path: &Path, mode: Mode) -> Result<PathBuf, NkError> {
        let user = path
            .to_str()
            .ok_or_else(|| NkError::new(1001).with_message("路径不是合法 UTF-8".to_string()))?;
        resolve_checked(&self.root, user, mode)
    }
}

impl SafeFs for RealFs {
    fn read_bytes(&self, path: &Path, max_bytes: u64) -> Result<Vec<u8>, NkError> {
        let safe = self.resolve(path, Mode::Read)?;
        let meta = std::fs::metadata(&safe).map_err(|e| {
            NkError::new(1003).with_message(format!("读不到 {}：{e}", safe.display()))
        })?;
        if !meta.is_file() {
            return Err(
                NkError::new(1003).with_message(format!("目标不是文件：{}", safe.display()))
            );
        }
        let limit = max_bytes.min(self.max_read_bytes);
        if meta.len() > limit {
            return Err(NkError::new(1004).with_message(format!(
                "文件 {} 字节，超过上限 {} 字节",
                meta.len(),
                limit
            )));
        }
        std::fs::read(&safe).map_err(|e| {
            NkError::new(2001).with_message(format!("读取 {} 失败：{e}", safe.display()))
        })
    }

    fn write_atomic(&self, path: &Path, bytes: &[u8]) -> Result<(), NkError> {
        let safe = self.resolve(path, Mode::Write)?;
        let parent = safe
            .parent()
            .ok_or_else(|| NkError::new(1001).with_message("写入目标没有父目录".to_string()))?;
        let tmp = parent.join(format!(".novakit-write-{}.tmp", nanos()));

        write_synced(&tmp, bytes)?;
        if let Err(err) = std::fs::rename(&tmp, &safe) {
            if let Err(clean) = std::fs::remove_file(&tmp) {
                eprintln!("清理临时文件失败 {}：{clean}", tmp.display());
            }
            return Err(
                NkError::new(4001).with_message(format!("写入 {} 失败：{err}", safe.display()))
            );
        }
        Ok(())
    }

    fn ensure_temp_dir(&self, prefix: &str) -> Result<PathBuf, NkError> {
        check_segment(prefix)?;
        let dir = self.temp_root.join(format!("{prefix}-{}", nanos()));
        std::fs::create_dir_all(&dir).map_err(|e| {
            NkError::new(4001).with_message(format!("创建临时目录 {} 失败：{e}", dir.display()))
        })?;
        Ok(dir)
    }

    fn move_to_trash(&self, path: &Path) -> Result<(), NkError> {
        let safe = self.resolve(path, Mode::Read)?;
        std::fs::create_dir_all(&self.trash_root)
            .map_err(|e| NkError::new(4001).with_message(format!("创建废纸篓目录失败：{e}")))?;
        let name = safe
            .file_name()
            .ok_or_else(|| NkError::new(1001).with_message("不能把根目录移入废纸篓".to_string()))?;
        let dest = self
            .trash_root
            .join(format!("{}-{}", nanos(), name.to_string_lossy()));

        match std::fs::rename(&safe, &dest) {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == std::io::ErrorKind::CrossesDevices => {
                copy_tree(&safe, &dest)?;
                remove_tree(&safe)?;
                Ok(())
            }
            Err(err) => Err(NkError::new(4001)
                .with_message(format!("移入废纸篓失败 {}：{err}", safe.display()))),
        }
    }
}

fn nanos() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos())
}

fn write_synced(path: &Path, bytes: &[u8]) -> Result<(), NkError> {
    let mut file = std::fs::File::create(path).map_err(|e| {
        NkError::new(4001).with_message(format!("创建 {} 失败：{e}", path.display()))
    })?;
    file.write_all(bytes)
        .map_err(|e| NkError::new(4001).with_message(format!("写 {} 失败：{e}", path.display())))?;
    file.sync_all().map_err(|e| {
        NkError::new(4001).with_message(format!("落盘 {} 失败：{e}", path.display()))
    })?;
    Ok(())
}

fn copy_tree(from: &Path, to: &Path) -> Result<(), NkError> {
    if from.is_dir() {
        std::fs::create_dir_all(to).map_err(|e| {
            NkError::new(4001).with_message(format!("建目录 {} 失败：{e}", to.display()))
        })?;
        for entry in std::fs::read_dir(from).map_err(|e| {
            NkError::new(4001).with_message(format!("读目录 {} 失败：{e}", from.display()))
        })? {
            let entry =
                entry.map_err(|e| NkError::new(4001).with_message(format!("遍历失败：{e}")))?;
            copy_tree(&entry.path(), &to.join(entry.file_name()))?;
        }
        return Ok(());
    }
    std::fs::copy(from, to).map_err(|e| {
        NkError::new(4001).with_message(format!(
            "复制 {} → {} 失败：{e}",
            from.display(),
            to.display()
        ))
    })?;
    Ok(())
}

fn remove_tree(path: &Path) -> Result<(), NkError> {
    let result = if path.is_dir() {
        std::fs::remove_dir_all(path)
    } else {
        std::fs::remove_file(path)
    };
    result
        .map_err(|e| NkError::new(4001).with_message(format!("删除 {} 失败：{e}", path.display())))
}
