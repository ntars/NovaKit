// SPDX-License-Identifier: Apache-2.0

//! 验收命令哈希台账（§0A.6）
//!
//! `xtask/ACCEPTANCE.sha256` 记录门禁实现文件与契约文件的哈希。
//! 改这些必须同时在 `xtask/ACCEPTANCE.log` 追加一行理由，并由人签字。

use anyhow::{Result, bail};
use sha2::{Sha256, Digest};
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::Path;

/// 台账文件路径（相对于仓库根）
pub const ACCEPTANCE_SHA256: &str = "xtask/ACCEPTANCE.sha256";
/// 修改登记日志路径（相对于仓库根）
pub const ACCEPTANCE_LOG: &str = "xtask/ACCEPTANCE.log";

/// 需要纳入台账的文件列表（门禁实现 + 契约文件）
pub fn tracked_files(root: &Path) -> Vec<String> {
    let mut files = Vec::new();

    // 门禁实现文件（gates/ 目录下的所有 .rs 文件）
    let gates_dir = root.join("crates/novakit-xtask/src/gates");
    if gates_dir.is_dir() {
        if let Ok(entries) = fs::read_dir(&gates_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().map_or(false, |ext| ext == "rs") {
                    files.push(
                        path.strip_prefix(root)
                            .expect("路径在仓库内")
                            .to_string_lossy()
                            .into_owned(),
                    );
                }
            }
        }
    }

    // 契约文件（contracts/ 目录下的所有 .json 文件）
    let contracts_dir = root.join("contracts");
    if contracts_dir.is_dir() {
        if let Ok(entries) = fs::read_dir(&contracts_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().map_or(false, |ext| ext == "json") {
                    files.push(
                        path.strip_prefix(root)
                            .expect("路径在仓库内")
                            .to_string_lossy()
                            .into_owned(),
                    );
                }
            }
        }
    }

    files.sort();
    files
}

/// 计算单个文件的 SHA-256 哈希（十六进制字符串）
fn file_sha256(root: &Path, relative_path: &str) -> Result<String> {
    let full_path = root.join(relative_path);
    let content = fs::read(&full_path)
        .map_err(|e| anyhow::anyhow!("读取 {} 失败: {e}", relative_path))?;
    let mut hasher = Sha256::new();
    hasher.update(&content);
    Ok(format!("{:x}", hasher.finalize()))
}

/// 生成/更新台账（--seal）
pub fn seal(root: &Path) -> Result<()> {
    let files = tracked_files(root);
    if files.is_empty() {
        bail!("没有可纳入台账的文件");
    }

    let mut entries: BTreeMap<String, String> = BTreeMap::new();
    for file in &files {
        let hash = file_sha256(root, file)?;
        entries.insert(file.clone(), hash);
    }

    // 写入台账文件（按文件名排序）
    let sha256_path = root.join(ACCEPTANCE_SHA256);
    // 确保 xtask/ 目录存在（seal 命令首次运行时可能不存在）
    if let Some(parent) = sha256_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut file = fs::File::create(&sha256_path)?;
    writeln!(file, "# NovaKit 验收命令哈希台账（§0A.6）")?;
    writeln!(file, "# 生成时间: {}", chrono::Utc::now().format("%Y-%m-%d %H:%M:%S UTC"))?;
    writeln!(file, "# 格式: <relative_path> <sha256_hash>")?;
    writeln!(file)?;

    for (path, hash) in &entries {
        writeln!(file, "{}  {}", path, hash)?;
    }

    println!("台账已生成: {}（{} 个文件）", ACCEPTANCE_SHA256, entries.len());
    Ok(())
}

/// 解析已有台账中的条目（跳过注释和空行）
fn parse_existing(root: &Path) -> Result<BTreeMap<String, String>> {
    let sha256_path = root.join(ACCEPTANCE_SHA256);
    let content = fs::read_to_string(&sha256_path)?;
    let mut map = BTreeMap::new();
    for line in content.lines() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.splitn(2, ' ').collect();
        if parts.len() == 2 {
            map.insert(parts[0].trim().to_string(), parts[1].trim().to_string());
        }
    }
    Ok(map)
}

/// 计算当前所有跟踪文件的哈希
fn compute_current_hashes(root: &Path) -> Result<BTreeMap<String, String>> {
    let mut map = BTreeMap::new();
    for f in tracked_files(root) {
        let hash = file_sha256(root, &f)?;
        map.insert(f, hash);
    }
    Ok(map)
}

/// 检查单个文件是否在台账日志中登记了修改理由
fn is_log_registered(root: &Path, path: &str) -> Result<bool> {
    let log_path = root.join(ACCEPTANCE_LOG);
    if !log_path.exists() {
        return Ok(false);
    }
    let log_content = fs::read_to_string(&log_path)?;
    Ok(log_content.lines().any(|line| {
        line.contains(path) && (line.contains("MODIFIED") || line.contains("修改"))
    }))
}

/// 验证台账（--verify）
pub fn verify(root: &Path) -> Result<()> {
    let sha256_path = root.join(ACCEPTANCE_SHA256);
    if !sha256_path.exists() {
        bail!("台账不存在，请先运行 `cargo xtask acceptance --seal`");
    }

    let existing = parse_existing(root)?;
    let current_entries = compute_current_hashes(root)?;

    let mut modified: Vec<String> = Vec::new();
    let mut unregistered: Vec<String> = Vec::new();

    for (path, current_hash) in &current_entries {
        match existing.get(path) {
            Some(stored_hash) => {
                if stored_hash != current_hash && !is_log_registered(root, path)? {
                    unregistered.push(path.clone());
                } else if stored_hash != current_hash {
                    modified.push(format!("{} (已登记)", path));
                }
            }
            None => {
                unregistered.push(path.clone());
            }
        }
    }

    for path in existing.keys() {
        if !current_entries.contains_key(path) {
            unregistered.push(format!("{} (已删除)", path));
        }
    }

    if unregistered.is_empty() {
        println!("台账校验通过: {} 个文件全部一致", current_entries.len());
        Ok(())
    } else {
        println!("台账校验失败:");
        for m in &modified {
            println!("  MODIFIED (已登记): {}", m);
        }
        for u in &unregistered {
            println!("  MODIFIED (未登记): {}", u);
        }
        bail!("{} 个文件有未登记修改", unregistered.len());
    }
}
