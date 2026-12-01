// SPDX-License-Identifier: Apache-2.0

//! `hash.rs`（T-M3-04）：文件哈希——blake3 / sha256 / md5。
//!
//! 全部走 `SafeFs::read_stream` 分块读取：**大文件不进内存**，也不 `File::open` 绕过 SafePath
//! （手册 T-M3-04 的失败回退点明禁止这条路）。

use novakit_core::fs::safe_fs::SafeFs;
use serde::Serialize;
use std::path::Path;

use crate::Result;

/// 流式读取的分块大小。
pub const CHUNK_BYTES: usize = 256 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Algorithm {
    Blake3,
    Sha256,
    Md5,
}

impl Algorithm {
    /// 接受 `blake3` / `sha256` / `md5`，大小写无关；其它一律 `1001`。
    pub fn parse(label: &str) -> Result<Self> {
        match label.trim().to_ascii_lowercase().as_str() {
            "blake3" => Ok(Self::Blake3),
            "sha256" | "sha-256" => Ok(Self::Sha256),
            "md5" => Ok(Self::Md5),
            other => Err(crate::invalid_input(format!(
                "不支持的哈希算法：{other}（可选 blake3 / sha256 / md5）"
            ))),
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Blake3 => "blake3",
            Self::Sha256 => "sha256",
            Self::Md5 => "md5",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HashResult {
    pub path: String,
    pub algorithm: &'static str,
    pub hex: String,
    pub bytes: u64,
}

/// 算单个算法的哈希。
pub fn hash_file(fs: &dyn SafeFs, path: &Path, algorithm: Algorithm) -> Result<HashResult> {
    let (hex, bytes) = match algorithm {
        Algorithm::Blake3 => blake3_hex(fs, path)?,
        Algorithm::Sha256 => sha256_hex(fs, path)?,
        Algorithm::Md5 => md5_hex(fs, path)?,
    };
    Ok(HashResult {
        path: path.to_string_lossy().into_owned(),
        algorithm: algorithm.label(),
        hex,
        bytes,
    })
}

/// 一次算多个算法；调用方给 `&[Algorithm::Blake3, Algorithm::Sha256]` 之类。
pub fn hash_all(fs: &dyn SafeFs, path: &Path, algorithms: &[Algorithm]) -> Result<Vec<HashResult>> {
    if algorithms.is_empty() {
        return Err(crate::invalid_input("至少需要一个哈希算法".to_string()));
    }
    algorithms
        .iter()
        .map(|algorithm| hash_file(fs, path, *algorithm))
        .collect()
}

fn blake3_hex(fs: &dyn SafeFs, path: &Path) -> Result<(String, u64)> {
    let mut hasher = blake3::Hasher::new();
    let bytes = fs.read_stream(path, CHUNK_BYTES, &mut |chunk| {
        hasher.update(chunk);
        Ok(())
    })?;
    Ok((hasher.finalize().to_hex().to_string(), bytes))
}

fn sha256_hex(fs: &dyn SafeFs, path: &Path) -> Result<(String, u64)> {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    let bytes = fs.read_stream(path, CHUNK_BYTES, &mut |chunk| {
        hasher.update(chunk);
        Ok(())
    })?;
    Ok((to_hex(&hasher.finalize()), bytes))
}

fn md5_hex(fs: &dyn SafeFs, path: &Path) -> Result<(String, u64)> {
    use md5::{Digest, Md5};
    let mut hasher = Md5::new();
    let bytes = fs.read_stream(path, CHUNK_BYTES, &mut |chunk| {
        hasher.update(chunk);
        Ok(())
    })?;
    Ok((to_hex(&hasher.finalize()), bytes))
}

fn to_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use novakit_core::fs::safe_fs::RealFs;
    use std::fs;

    fn sandbox(name: &str) -> (std::path::PathBuf, RealFs) {
        let dir = std::env::temp_dir().join(format!("novakit-hash-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("建临时目录");
        let fs = RealFs::new(dir.clone(), dir.join("tmp"), dir.join("trash"), 1024 * 1024);
        (dir, fs)
    }

    // 官方测试向量：输入 "abc"。
    const ABC_BLAKE3: &str = "6437b3ac38465133ffb63b75273a8db548c558465d79db03fd359c6cd5bd9d85";
    const ABC_SHA256: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    const ABC_MD5: &str = "900150983cd24fb0d6963f7d28e17f72";

    #[test]
    fn test_hash_three_algorithms_match_known_vectors() {
        let (dir, fs) = sandbox("abc");
        fs::write(dir.join("abc.txt"), b"abc").expect("写夹具");
        let path = dir.join("abc.txt");

        let blake = hash_file(&fs, &path, Algorithm::Blake3).expect("blake3");
        assert_eq!(blake.hex, ABC_BLAKE3);
        assert_eq!(blake.bytes, 3);
        assert_eq!(blake.algorithm, "blake3");

        let sha = hash_file(&fs, &path, Algorithm::Sha256).expect("sha256");
        assert_eq!(sha.hex, ABC_SHA256);

        let md5 = hash_file(&fs, &path, Algorithm::Md5).expect("md5");
        assert_eq!(md5.hex, ABC_MD5);
    }

    #[test]
    fn test_hash_all_returns_every_algorithm() {
        let (dir, fs) = sandbox("all");
        fs::write(dir.join("abc.txt"), b"abc").expect("写夹具");
        let results = hash_all(
            &fs,
            &dir.join("abc.txt"),
            &[Algorithm::Blake3, Algorithm::Sha256, Algorithm::Md5],
        )
        .expect("三个算法");
        assert_eq!(results.len(), 3);
        assert_eq!(results[0].hex, ABC_BLAKE3);
        assert_eq!(results[2].hex, ABC_MD5);
    }

    #[test]
    fn test_empty_file_hashes_are_stable() {
        let (dir, fs) = sandbox("empty");
        fs::write(dir.join("empty.bin"), b"").expect("写夹具");
        let sha = hash_file(&fs, &dir.join("empty.bin"), Algorithm::Sha256).expect("sha256");
        assert_eq!(
            sha.hex,
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(sha.bytes, 0);
    }

    #[test]
    fn test_large_file_is_streamed_in_chunks() {
        let (dir, fs) = sandbox("large");
        let payload = vec![b'a'; CHUNK_BYTES * 2 + 7];
        fs::write(dir.join("big.bin"), &payload).expect("写夹具");
        let result = hash_file(&fs, &dir.join("big.bin"), Algorithm::Blake3).expect("blake3");
        assert_eq!(result.bytes, payload.len() as u64);
        // 与一次性哈希一致，证明分块没有漏字节。
        let direct = blake3::hash(&payload).to_hex().to_string();
        assert_eq!(result.hex, direct);
    }

    #[test]
    fn test_unknown_algorithm_is_1001() {
        let err = Algorithm::parse("crc32").unwrap_err();
        assert_eq!(err.code, 1001);
        assert!(err.message.contains("不支持的哈希算法"), "{}", err.message);
    }

    #[test]
    fn test_parse_accepts_aliases() {
        assert_eq!(Algorithm::parse("BLAKE3").expect("大写"), Algorithm::Blake3);
        assert_eq!(
            Algorithm::parse(" sha-256 ").expect("别名"),
            Algorithm::Sha256
        );
        assert_eq!(Algorithm::parse("Md5").expect("混写"), Algorithm::Md5);
    }

    #[test]
    fn test_empty_algorithm_list_is_1001() {
        let (dir, fs) = sandbox("noalgo");
        fs::write(dir.join("x.txt"), b"x").expect("写夹具");
        let err = hash_all(&fs, &dir.join("x.txt"), &[]).unwrap_err();
        assert_eq!(err.code, 1001);
    }
}
