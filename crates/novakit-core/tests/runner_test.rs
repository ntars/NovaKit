// SPDX-License-Identifier: Apache-2.0

//! C0.8 验收：`cargo test -p novakit-core --test runner_test`
//!
//! 覆盖 Runner 四条硬约束：参数数组不经 shell、超时（3004）、输出上限（truncated）、取消（1007）；
//! 以及退出码透传、启动失败、逐行回调。

use novakit_core::proc::cancel::CancellationToken;
use novakit_core::proc::runner::{ProcOutput, Runner, StdRunner, args_of, which};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let path = std::env::temp_dir().join(format!(
            "novakit-runner-{tag}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&path).expect("创建临时目录");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        if let Err(err) = std::fs::remove_dir_all(&self.0) {
            eprintln!("清理临时目录失败 {}: {err}", self.0.display());
        }
    }
}

fn bin(name: &str) -> PathBuf {
    which(name).unwrap_or_else(|| panic!("测试需要系统命令 {name}"))
}

fn runner() -> StdRunner {
    StdRunner::with_limits(
        4 * 1024 * 1024,
        Duration::from_millis(5),
        Duration::from_millis(200),
    )
}

#[test]
fn test_run_captures_stdout_and_exit_code() {
    let out = runner()
        .run(
            &bin("echo"),
            &args_of(&["hello", "world"]),
            Duration::from_secs(5),
            1024,
        )
        .expect("echo 应成功");
    assert!(out.success());
    assert_eq!(out.code, 0);
    assert_eq!(out.stdout, "hello world\n");
    assert!(!out.truncated);
}

#[test]
fn test_args_never_go_through_shell() {
    let dangerous = "a; echo pwned | cat";
    let out = runner()
        .run(
            &bin("echo"),
            &args_of(&[dangerous]),
            Duration::from_secs(5),
            1024,
        )
        .expect("echo 应成功");
    assert_eq!(
        out.stdout.trim_end(),
        dangerous,
        "参数必须原样传递，不能被 shell 解释"
    );
    assert!(!out.stdout.contains("pwned\npwned"));
}

#[test]
fn test_nonzero_exit_is_returned_not_converted_to_error() {
    let out = runner()
        .run(
            &bin("ls"),
            &args_of(&["/definitely-not-here-novakit"]),
            Duration::from_secs(5),
            4096,
        )
        .expect("退出码非 0 不应变成 Err");
    assert!(!out.success());
    assert_ne!(out.code, 0);
    assert!(!out.stderr.is_empty());
}

#[test]
fn test_timeout_returns_3004() {
    let started = Instant::now();
    let err = runner()
        .run(
            &bin("sleep"),
            &args_of(&["5"]),
            Duration::from_millis(200),
            1024,
        )
        .expect_err("超时应失败");
    let elapsed = started.elapsed();
    assert_eq!(err.code, 3004);
    assert_eq!(err.name, "TASK_TIMEOUT");
    assert!(
        elapsed < Duration::from_secs(3),
        "超时后必须尽快结束，实际 {elapsed:?}"
    );
}

#[test]
fn test_output_limit_truncates_but_drains() {
    let dir = TempDir::new("limit");
    let file = dir.path().join("big.txt");
    std::fs::write(&file, vec![b'x'; 100 * 1024]).expect("写大文件");

    let out = runner()
        .run(
            &bin("cat"),
            &[file.to_string_lossy().to_string()],
            Duration::from_secs(10),
            1024,
        )
        .expect("cat 应成功");
    assert_eq!(out.stdout.len(), 1024, "必须恰好截到上限");
    assert!(out.truncated, "截断必须被标记");
}

#[test]
fn test_missing_binary_is_reported() {
    let err = runner()
        .run(
            Path::new("/nonexistent/novakit-probe"),
            &[],
            Duration::from_secs(1),
            1024,
        )
        .expect_err("不存在的可执行文件应失败");
    assert_eq!(err.code, 2001);
}

#[test]
fn test_streaming_emits_each_line() {
    let dir = TempDir::new("stream");
    let file = dir.path().join("lines.txt");
    std::fs::write(&file, "alpha\nbeta\ngamma\n").expect("写三行文件");

    let mut lines = Vec::new();
    let out = runner()
        .run_streaming(
            &bin("cat"),
            &[file.to_string_lossy().to_string()],
            CancellationToken::new(),
            &mut |line| lines.push(line.to_string()),
        )
        .expect("streaming 应成功");
    assert_eq!(lines, vec!["alpha", "beta", "gamma"]);
    assert!(out.success());
}

#[test]
fn test_streaming_cancel_returns_1007() {
    let token = CancellationToken::new();
    let trigger = token.clone();
    let handle = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(150));
        trigger.cancel();
    });

    let started = Instant::now();
    let err = runner()
        .run_streaming(&bin("sleep"), &args_of(&["10"]), token, &mut |_line| {})
        .expect_err("取消应失败");
    let elapsed = started.elapsed();
    handle.join().expect("取消线程");

    assert_eq!(err.code, 1007);
    assert_eq!(err.name, "TOOL_CANCELLED");
    assert!(
        elapsed < Duration::from_secs(5),
        "取消后必须尽快退出，实际 {elapsed:?}"
    );
}

#[test]
fn test_proc_output_success_flag() {
    assert!(ProcOutput::default().success());
    assert!(
        !ProcOutput {
            code: 1,
            ..ProcOutput::default()
        }
        .success()
    );
}
