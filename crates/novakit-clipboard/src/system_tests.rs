// SPDX-License-Identifier: Apache-2.0

use super::*;
use novakit_core::proc::runner::StdRunner;

/// 造一个假的 `pbcopy`：把 stdin 原样写进 `sink`。
fn fake_pbcopy(dir: &std::path::Path, sink: &std::path::Path) -> std::path::PathBuf {
    let path = dir.join("fake-pbcopy.sh");
    let body = format!("#!/bin/sh\ncat > '{}'\n", sink.display());
    std::fs::write(&path, body).expect("写假 pbcopy");
    make_executable(&path);
    path
}

/// 造一个假的 `pbpaste`：把 `source` 打到 stdout；`code` 非 0 时只写 stderr。
fn fake_pbpaste(dir: &std::path::Path, source: &std::path::Path, code: i32) -> std::path::PathBuf {
    let path = dir.join(format!("fake-pbpaste-{code}.sh"));
    let body = if code == 0 {
        format!("#!/bin/sh\ncat '{}'\n", source.display())
    } else {
        format!("#!/bin/sh\necho 'clipboard unavailable' >&2\nexit {code}\n")
    };
    std::fs::write(&path, body).expect("写假 pbpaste");
    make_executable(&path);
    path
}

fn make_executable(path: &std::path::Path) {
    use std::os::unix::fs::PermissionsExt;
    let mut perms = std::fs::metadata(path).expect("metadata").permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(path, perms).expect("chmod");
}

fn workspace(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join("novakit-clipboard-sys").join(tag);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("建目录");
    dir
}

#[test]
fn test_write_text_feeds_stdin_to_pbcopy() {
    let dir = workspace("write");
    let sink = dir.join("clip.txt");
    let bin = fake_pbcopy(&dir, &sink);
    let runner = StdRunner::default();

    write_text_with(&runner, &bin, "第一行\n第二行").expect("写剪贴板");

    let written = std::fs::read_to_string(&sink).expect("读回");
    assert_eq!(written, "第一行\n第二行", "stdin 必须原样进 pbcopy");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn test_write_empty_text_is_1001() {
    let dir = workspace("write-empty");
    let sink = dir.join("clip.txt");
    let bin = fake_pbcopy(&dir, &sink);
    let runner = StdRunner::default();
    let error = write_text_with(&runner, &bin, "").expect_err("空文本不能写");
    assert_eq!(error.code, 1001);
    assert!(!sink.exists(), "报错时不该产生文件");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn test_read_text_returns_pbpaste_stdout() {
    let dir = workspace("read");
    let source = dir.join("source.txt");
    std::fs::write(&source, "剪贴板里的内容\n").expect("写源");
    let bin = fake_pbpaste(&dir, &source, 0);
    let runner = StdRunner::default();

    let text = read_text_with(&runner, &bin).expect("读剪贴板");
    assert_eq!(text, "剪贴板里的内容\n");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn test_empty_clipboard_is_empty_string_not_error() {
    let dir = workspace("empty");
    let source = dir.join("empty.txt");
    std::fs::write(&source, "").expect("写空源");
    let bin = fake_pbpaste(&dir, &source, 0);
    let runner = StdRunner::default();
    assert_eq!(read_text_with(&runner, &bin).expect("空剪贴板合法"), "");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn test_read_failure_is_2003_with_stderr() {
    let dir = workspace("fail");
    let source = dir.join("unused.txt");
    std::fs::write(&source, "").expect("写源");
    let bin = fake_pbpaste(&dir, &source, 3);
    let runner = StdRunner::default();
    let error = read_text_with(&runner, &bin).expect_err("非 0 退出必须报错");
    assert_eq!(error.code, 2003);
    assert_eq!(error.name, "CLIPBOARD_ACCESS_DENIED");
    assert!(error.message.contains("退出码 3"), "{}", error.message);
    assert!(
        error.message.contains("clipboard unavailable"),
        "要带 stderr 原文：{}",
        error.message
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn test_binary_paths_are_absolute() {
    assert!(pbpaste_binary().is_absolute(), "必须是绝对路径");
    assert!(pbcopy_binary().is_absolute());
}
