// SPDX-License-Identifier: Apache-2.0

//! 系统剪贴板读写（T-M4-08）：走 macOS 自带的 `pbpaste` / `pbcopy`。
//!
//! 不引第三方剪贴板 crate：`pbcopy` 要读 stdin，所以用 `Runner::run_with_input`。
//! 失败一律 2003 `CLIPBOARD_ACCESS_DENIED`，不返回空串冒充成功。

use std::path::PathBuf;
use std::time::Duration;

use novakit_core::proc::runner::Runner;

use crate::{Result, clipboard_denied, invalid_input};

/// 单次读写超时。
pub const CLIPBOARD_TIMEOUT: Duration = Duration::from_secs(5);
/// 单次读取上限（8 MiB）。
pub const MAX_CLIPBOARD_BYTES: usize = 8 * 1024 * 1024;

/// 读剪贴板用的可执行文件。
#[must_use]
pub fn pbpaste_binary() -> PathBuf {
    pick(&["/usr/bin/pbpaste", "/bin/pbpaste"])
}

/// 写剪贴板用的可执行文件。
#[must_use]
pub fn pbcopy_binary() -> PathBuf {
    pick(&["/usr/bin/pbcopy", "/bin/pbcopy"])
}

fn pick(candidates: &[&str]) -> PathBuf {
    for candidate in candidates {
        let path = PathBuf::from(candidate);
        if path.exists() {
            return path;
        }
    }
    PathBuf::from(candidates[0])
}

/// 读系统剪贴板的文本；空剪贴板返回空串（这是合法状态，不是错误）。
pub fn read_text(runner: &dyn Runner) -> Result<String> {
    read_text_with(runner, &pbpaste_binary())
}

/// 指定可执行文件读取（测试与非常规安装位置用）。
pub fn read_text_with(runner: &dyn Runner, bin: &std::path::Path) -> Result<String> {
    let output = runner.run(bin, &[], CLIPBOARD_TIMEOUT, MAX_CLIPBOARD_BYTES)?;
    if !output.success() {
        let stderr: String = output.stderr.chars().take(300).collect();
        return Err(clipboard_denied().with_message(format!(
            "读取剪贴板失败（退出码 {}）：{stderr}",
            output.code
        )));
    }
    Ok(output.stdout)
}

/// 写系统剪贴板。
pub fn write_text(runner: &dyn Runner, text: &str) -> Result<()> {
    write_text_with(runner, &pbcopy_binary(), text)
}

/// 指定可执行文件写入（测试与非常规安装位置用）。
pub fn write_text_with(runner: &dyn Runner, bin: &std::path::Path, text: &str) -> Result<()> {
    if text.is_empty() {
        return Err(invalid_input("剪贴板文本为空"));
    }
    let output = runner.run_with_input(
        bin,
        &[],
        text.as_bytes(),
        CLIPBOARD_TIMEOUT,
        MAX_CLIPBOARD_BYTES,
    )?;
    if !output.success() {
        let stderr: String = output.stderr.chars().take(300).collect();
        return Err(clipboard_denied().with_message(format!(
            "写入剪贴板失败（退出码 {}）：{stderr}",
            output.code
        )));
    }
    Ok(())
}

#[cfg(test)]
#[path = "system_tests.rs"]
mod tests;
