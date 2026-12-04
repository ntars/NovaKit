// SPDX-License-Identifier: Apache-2.0

use novakit_core::fs::safe_fs::{RealFs, SafeFs};
use std::path::Path;

pub fn compare_files(
    fs: &RealFs,
    path1: &str,
    path2: &str,
) -> Result<String, crate::NkError> {
    let mut content1 = Vec::new();
    fs.read_stream(Path::new(path1), 4096, &mut |chunk| {
        content1.extend_from_slice(chunk);
        Ok(())
    })?;

    let mut content2 = Vec::new();
    fs.read_stream(Path::new(path2), 4096, &mut |chunk| {
        content2.extend_from_slice(chunk);
        Ok(())
    })?;

    let text1 = String::from_utf8(content1).map_err(|_| {
        crate::NkError::new(1003).with_message(format!("文件 {} 非 UTF-8", path1))
    })?;

    let text2 = String::from_utf8(content2).map_err(|_| {
        crate::NkError::new(1003).with_message(format!("文件 {} 非 UTF-8", path2))
    })?;

    let diff = compute_diff(&text1, &text2);
    Ok(diff)
}

fn compute_diff(content1: &str, content2: &str) -> String {
    let lines1: Vec<&str> = content1.lines().collect();
    let lines2: Vec<&str> = content2.lines().collect();

    let mut diff = String::new();
    diff.push_str("=== 差异对比 ===\n\n");

    if lines1.len() != lines2.len() {
        diff.push_str(&format!("行数不同: {} vs {}\n", lines1.len(), lines2.len()));
    }

    let min_len = std::cmp::min(lines1.len(), lines2.len());
    for i in 0..min_len {
        if lines1[i] != lines2[i] {
            diff.push_str(&format!("第 {} 行不同:\n", i + 1));
            diff.push_str(&format!("- {}\n", lines1[i]));
            diff.push_str(&format!("+ {}\n", lines2[i]));
        }
    }

    if !diff.contains("不同") {
        diff.push_str("无差异");
    }

    diff
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compare_same_files() {
        let temp_dir = std::env::temp_dir();
        let fs = RealFs::new(
            temp_dir.clone(),
            temp_dir.join("novakit-temp"),
            temp_dir.join("novakit-trash"),
            10 * 1024 * 1024,
        );
        let content = "line1\nline2\n";
        let path1 = temp_dir.join("test_compare_1.txt");
        let path2 = temp_dir.join("test_compare_2.txt");
        std::fs::write(&path1, content).unwrap();
        std::fs::write(&path2, content).unwrap();

        let result = compare_files(
            &fs,
            path1.to_str().unwrap(),
            path2.to_str().unwrap(),
        );
        assert!(result.is_ok());

        std::fs::remove_file(&path1).ok();
        std::fs::remove_file(&path2).ok();
    }

    #[test]
    fn test_compare_different_files() {
        let temp_dir = std::env::temp_dir();
        let fs = RealFs::new(
            temp_dir.clone(),
            temp_dir.join("novakit-temp"),
            temp_dir.join("novakit-trash"),
            10 * 1024 * 1024,
        );
        let path1 = temp_dir.join("test_diff_1.txt");
        let path2 = temp_dir.join("test_diff_2.txt");
        std::fs::write(&path1, "hello\nworld\n").unwrap();
        std::fs::write(&path2, "hello\nearth\n").unwrap();

        let result = compare_files(
            &fs,
            path1.to_str().unwrap(),
            path2.to_str().unwrap(),
        );
        assert!(result.is_ok());
        let diff = result.unwrap();
        assert!(diff.contains("不同"));

        std::fs::remove_file(&path1).ok();
        std::fs::remove_file(&path2).ok();
    }
}
