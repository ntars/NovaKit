// SPDX-License-Identifier: Apache-2.0

//! Runner：外部程序的唯一入口（手册 688/1087/894）。
//!
//! 四条硬约束，每条都有测试：
//! 1. **参数数组不经 shell**：`Command::new(bin).args(args)`，`a; rm -rf /` 只是一个普通参数。
//! 2. **超时到点先 SIGTERM，宽限 2s 再 SIGKILL**（手册 894），超时返回 3004。
//! 3. **输出上限**：超出部分继续 drain（否则子进程写管道阻塞会卡死）但丢弃，标 `truncated`。
//! 4. **取消**：`cancel()` 后 2s 内必须停，停不下来强杀，返回 1007。

use super::cancel::CancellationToken;
use crate::error::NkError;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// 附录 D 基线 `ProcOutput` 的三个字段 + 截断标记（截断标记是 18.2 `meta.truncated` 的来源）。
#[derive(Debug, Clone, Default)]
pub struct ProcOutput {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
    pub truncated: bool,
}

impl ProcOutput {
    #[must_use]
    pub fn success(&self) -> bool {
        self.code == 0
    }
}

pub trait Runner: Send + Sync {
    fn run(
        &self,
        bin: &Path,
        args: &[String],
        timeout: Duration,
        max_bytes: usize,
    ) -> Result<ProcOutput, NkError>;

    fn run_streaming(
        &self,
        bin: &Path,
        args: &[String],
        cancel: CancellationToken,
        on_line: &mut dyn FnMut(&str),
    ) -> Result<ProcOutput, NkError>;

    /// 把 `input` 喂给子进程 stdin 再回收输出。
    ///
    /// 默认实现直接判不支持，免得每个 Runner 都硬凑一个假实现；
    /// 需要写 stdin 的场景（`pbcopy` 这类过滤器）用 `StdRunner`。
    fn run_with_input(
        &self,
        bin: &Path,
        args: &[String],
        input: &[u8],
        timeout: Duration,
        max_bytes: usize,
    ) -> Result<ProcOutput, NkError> {
        let _ = (bin, args, input, timeout, max_bytes);
        Err(NkError::new(1001).with_message("该 Runner 不支持写入子进程 stdin".to_string()))
    }
}

/// 同步 Runner。`grace` 是 SIGTERM 与 SIGKILL 之间的宽限（手册 894 规定 2s）。
pub struct StdRunner {
    max_bytes: usize,
    poll_interval: Duration,
    grace: Duration,
}

impl Default for StdRunner {
    fn default() -> Self {
        Self {
            max_bytes: 4 * 1024 * 1024,
            poll_interval: Duration::from_millis(10),
            grace: Duration::from_secs(2),
        }
    }
}

impl StdRunner {
    /// 测试与特殊工具用：可调输出上限、轮询粒度与宽限。
    #[must_use]
    pub fn with_limits(max_bytes: usize, poll_interval: Duration, grace: Duration) -> Self {
        Self {
            max_bytes,
            poll_interval,
            grace,
        }
    }
}

impl StdRunner {
    /// 等子进程跑完并回收三路输出（`run` 与 `run_with_input` 共用）。
    fn drive(
        &self,
        mut child: Child,
        timeout: Duration,
        max_bytes: usize,
    ) -> Result<ProcOutput, NkError> {
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| NkError::new(1006).with_message("无法取得 stdout 管道".to_string()))?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| NkError::new(1006).with_message("无法取得 stderr 管道".to_string()))?;

        let limit = max_bytes.min(self.max_bytes);
        let out_handle = std::thread::spawn(move || read_capped(stdout, limit));
        let err_handle = std::thread::spawn(move || read_capped(stderr, limit));

        let started = Instant::now();
        let mut timed_out = false;
        loop {
            match child.try_wait() {
                Ok(Some(_)) => break,
                Ok(None) => {}
                Err(err) => {
                    return Err(NkError::new(1006).with_message(format!("等待进程失败：{err}")));
                }
            }
            if started.elapsed() >= timeout {
                terminate(&mut child, self.grace)?;
                timed_out = true;
                break;
            }
            std::thread::sleep(self.poll_interval);
        }

        let status = child
            .wait()
            .map_err(|err| NkError::new(1006).with_message(format!("回收进程失败：{err}")))?;
        let (stdout_text, out_cut) = join_reader(out_handle)?;
        let (stderr_text, err_cut) = join_reader(err_handle)?;

        if timed_out {
            return Err(NkError::new(3004).with_message(format!(
                "处理超时：已运行 {} 毫秒，上限 {} 毫秒",
                started.elapsed().as_millis(),
                timeout.as_millis()
            )));
        }

        Ok(ProcOutput {
            code: status.code().unwrap_or(-1),
            stdout: stdout_text,
            stderr: stderr_text,
            truncated: out_cut || err_cut,
        })
    }
}

impl Runner for StdRunner {
    fn run(
        &self,
        bin: &Path,
        args: &[String],
        timeout: Duration,
        max_bytes: usize,
    ) -> Result<ProcOutput, NkError> {
        let child = spawn(bin, args, false)?;
        self.drive(child, timeout, max_bytes)
    }

    fn run_with_input(
        &self,
        bin: &Path,
        args: &[String],
        input: &[u8],
        timeout: Duration,
        max_bytes: usize,
    ) -> Result<ProcOutput, NkError> {
        let mut child = spawn(bin, args, true)?;
        feed_stdin(&mut child, input)?;
        self.drive(child, timeout, max_bytes)
    }

    fn run_streaming(
        &self,
        bin: &Path,
        args: &[String],
        cancel: CancellationToken,
        on_line: &mut dyn FnMut(&str),
    ) -> Result<ProcOutput, NkError> {
        let mut child = spawn(bin, args, false)?;
        let (stdout, stderr) = take_pipes(&mut child)?;

        let limit = self.max_bytes;
        let (tx, rx) = mpsc::channel::<String>();
        let out_handle =
            std::thread::spawn(move || stream_lines(BufReader::new(stdout), limit, tx));
        let err_handle = std::thread::spawn(move || read_capped(stderr, limit));

        let cancelled = pump(
            &mut child,
            &rx,
            &cancel,
            on_line,
            self.poll_interval,
            self.grace,
        )?;

        // 子进程已退出时，管道里可能还有没取完的行。
        while let Ok(line) = rx.try_recv() {
            on_line(&line);
        }

        let status = child
            .wait()
            .map_err(|err| NkError::new(1006).with_message(format!("回收进程失败：{err}")))?;
        let (stdout_text, out_cut) = join_reader(out_handle)?;
        let (stderr_text, err_cut) = join_reader(err_handle)?;

        if cancelled {
            return Err(NkError::new(1007).with_message("任务已取消".to_string()));
        }

        Ok(ProcOutput {
            code: status.code().unwrap_or(-1),
            stdout: stdout_text,
            stderr: stderr_text,
            truncated: out_cut || err_cut,
        })
    }
}

/// 逐行泵：取到一行就回调，空闲时检查取消与退出。返回「是否被取消」。
fn pump(
    child: &mut Child,
    rx: &mpsc::Receiver<String>,
    cancel: &CancellationToken,
    on_line: &mut dyn FnMut(&str),
    poll: Duration,
    grace: Duration,
) -> Result<bool, NkError> {
    loop {
        if cancel.is_cancelled() {
            terminate(child, grace)?;
            return Ok(true);
        }
        match rx.recv_timeout(poll) {
            Ok(line) => {
                on_line(&line);
                continue;
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return Ok(false),
        }
        match child.try_wait() {
            Ok(Some(_)) => return Ok(false),
            Ok(None) => {}
            Err(err) => {
                return Err(NkError::new(1006).with_message(format!("等待进程失败：{err}")));
            }
        }
    }
}

fn take_pipes(
    child: &mut Child,
) -> Result<(std::process::ChildStdout, std::process::ChildStderr), NkError> {
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| NkError::new(1006).with_message("无法取得 stdout 管道".to_string()))?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| NkError::new(1006).with_message("无法取得 stderr 管道".to_string()))?;
    Ok((stdout, stderr))
}

fn spawn(bin: &Path, args: &[String], stdin_piped: bool) -> Result<Child, NkError> {
    if bin.as_os_str().is_empty() {
        return Err(NkError::new(1001).with_message("可执行文件路径为空".to_string()));
    }
    let stdin = if stdin_piped {
        Stdio::piped()
    } else {
        Stdio::null()
    };
    Command::new(bin)
        .args(args)
        .stdin(stdin)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|err| {
            NkError::new(2001).with_message(format!("启动 {} 失败：{err}", bin.display()))
        })
}

/// 后台线程把 `input` 写进子进程 stdin，写不完也不阻塞父进程回收。
fn feed_stdin(child: &mut Child, input: &[u8]) -> Result<(), NkError> {
    use std::io::Write;
    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| NkError::new(1006).with_message("无法取得 stdin 管道".to_string()))?;
    let data = input.to_vec();
    std::thread::spawn(move || {
        let _ = stdin.write_all(&data);
        let _ = stdin.flush();
    });
    Ok(())
}

/// 读到上限为止：超出后继续 drain 但丢弃，避免子进程被管道写阻塞。
fn read_capped<R: Read>(mut reader: R, limit: usize) -> (String, bool) {
    let mut collected = Vec::new();
    let mut buffer = [0u8; 8192];
    let mut truncated = false;
    loop {
        match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => {
                let room = limit.saturating_sub(collected.len());
                if room == 0 {
                    truncated = true;
                    continue;
                }
                let take = n.min(room);
                collected.extend_from_slice(&buffer[..take]);
                if take < n {
                    truncated = true;
                }
            }
            Err(_) => break,
        }
    }
    (String::from_utf8_lossy(&collected).to_string(), truncated)
}

fn stream_lines<R: BufRead>(reader: R, limit: usize, tx: mpsc::Sender<String>) -> (String, bool) {
    let mut collected = String::new();
    let mut truncated = false;
    for line in reader.lines() {
        let Ok(line) = line else { break };
        if collected.len() >= limit {
            truncated = true;
            continue;
        }
        collected.push_str(&line);
        collected.push('\n');
        if tx.send(line).is_err() {
            // 接收端已放弃（调用方提前返回），继续 drain 到 EOF。
            truncated = true;
        }
    }
    (collected, truncated)
}

fn join_reader(handle: std::thread::JoinHandle<(String, bool)>) -> Result<(String, bool), NkError> {
    handle
        .join()
        .map_err(|_| NkError::new(1006).with_message("读取子进程输出的线程崩溃".to_string()))
}

/// SIGTERM → 宽限 2s → SIGKILL。macOS 没有 std 的 SIGTERM，用 `/bin/kill` 直接 exec（不经 shell）。
fn terminate(child: &mut Child, grace: Duration) -> Result<(), NkError> {
    let pid = child.id().to_string();
    let sigterm = Command::new("/bin/kill")
        .args(["-TERM", &pid])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    if let Err(err) = sigterm {
        eprintln!("发送 SIGTERM 失败（pid {pid}）：{err}");
    }

    let deadline = Instant::now() + grace;
    while Instant::now() < deadline {
        match child.try_wait() {
            Ok(Some(_)) => return Ok(()),
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(err) => {
                return Err(NkError::new(1006).with_message(format!("等待进程退出失败：{err}")));
            }
        }
    }

    child
        .kill()
        .map_err(|err| NkError::new(1006).with_message(format!("强制结束进程失败：{err}")))?;
    child
        .wait()
        .map_err(|err| NkError::new(1006).with_message(format!("回收进程失败：{err}")))?;
    Ok(())
}

/// 供测试与工具层复用：把 `String` 参数转成 `&[String]`。
#[must_use]
pub fn args_of(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_string()).collect()
}

/// 便捷构造：给定可执行文件名，按 PATH 查找。
#[must_use]
pub fn which(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
}
