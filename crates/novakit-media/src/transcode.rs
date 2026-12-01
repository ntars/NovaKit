// SPDX-License-Identifier: Apache-2.0

//! 音视频转码（T-M5-03，T2）：调随包 ffmpeg，能取消，有进度，取消后不留临时文件。
//!
//! 三条硬规则：
//! 1. **只认随包 ffmpeg**（`component::locate`），找不到就 3002，不猜用户装了什么。
//! 2. **先写 `.part`，成功才改名**：中途被杀不会留下半个「看起来正常」的输出。
//! 3. **取消要清理**：`run_streaming` 返回 1007 时删掉 `.part`，不留垃圾。

use std::path::{Path, PathBuf};
use std::time::Duration;

use novakit_core::error::NkError;
use novakit_core::proc::cancel::CancellationToken;
use novakit_core::proc::runner::{Runner, StdRunner};
use serde::{Deserialize, Serialize};

use crate::component::{self, FFMPEG};
use crate::Result;

/// 临时文件后缀。
pub const PART_SUFFIX: &str = ".part";
/// 转码超时（两小时）。
pub const TRANSCODE_TIMEOUT: Duration = Duration::from_secs(2 * 60 * 60);
/// 输出上限（只收进度行，够用）。
pub const MAX_OUTPUT_BYTES: usize = 256 * 1024;
/// 允许的视频编码器：LGPL 构建里只有 `mpeg4`。
pub const VIDEO_CODECS: &[&str] = &["mpeg4"];
/// 允许的音频编码器。
pub const AUDIO_CODECS: &[&str] = &["aac", "copy", "none"];

/// 转码参数。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Options {
    pub video_codec: String,
    pub audio_codec: String,
    /// mpeg4 的质量因子，2（最好）..31（最差）。
    pub quality: u8,
    /// 长边上限，等比缩放。
    pub max_side: Option<u32>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            video_codec: "mpeg4".to_string(),
            audio_codec: "aac".to_string(),
            quality: 4,
            max_side: None,
        }
    }
}

impl Options {
    fn validate(&self) -> Result<()> {
        if !VIDEO_CODECS.contains(&self.video_codec.as_str()) {
            return Err(crate::invalid_input(format!(
                "LGPL 构建只支持这些视频编码器：{}（收到 {}）",
                VIDEO_CODECS.join("/"),
                self.video_codec
            )));
        }
        if !AUDIO_CODECS.contains(&self.audio_codec.as_str()) {
            return Err(crate::invalid_input(format!(
                "不支持的音频编码器：{}（可选 {}）",
                self.audio_codec,
                AUDIO_CODECS.join("/")
            )));
        }
        if !(2..=31).contains(&self.quality) {
            return Err(crate::invalid_input(format!(
                "质量因子 {} 越界，应在 2..=31",
                self.quality
            )));
        }
        Ok(())
    }
}

/// 进度回调的一帧。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Progress {
    /// 已处理到的媒体时间（毫秒）。
    pub out_time_ms: u64,
    /// 百分比；探测不到总时长时为 `None`。
    pub percent: Option<u8>,
}

/// 成功结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub output: PathBuf,
    pub bytes: u64,
    pub out_time_ms: u64,
}

/// 临时文件路径：`<stem>.part.<ext>`。
///
/// **必须保留扩展名**：ffmpeg 靠扩展名选封装格式，`out.mp4.part` 会让它报
/// 「无法从文件名推出格式」（退出码 234）。
#[must_use]
pub fn part_path(output: &Path) -> PathBuf {
    let parent = output.parent().unwrap_or_else(|| Path::new(""));
    let stem = output
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("output");
    match output.extension().and_then(|value| value.to_str()) {
        Some(ext) => parent.join(format!("{stem}{PART_SUFFIX}.{ext}")),
        None => parent.join(format!("{stem}{PART_SUFFIX}")),
    }
}

/// 拼 ffmpeg 参数：输入 → 编码 → 进度管道 → 临时输出。
#[must_use]
pub fn build_args(input: &Path, part: &Path, options: &Options) -> Vec<String> {
    let mut args: Vec<String> = vec![
        "-hide_banner".into(),
        "-nostdin".into(),
        "-y".into(),
        "-i".into(),
        input.display().to_string(),
        "-c:v".into(),
        options.video_codec.clone(),
        "-q:v".into(),
        options.quality.to_string(),
    ];
    if options.audio_codec == "none" {
        args.push("-an".into());
    } else {
        args.push("-c:a".into());
        args.push(options.audio_codec.clone());
    }
    if let Some(side) = options.max_side {
        args.push("-vf".into());
        args.push(format!("scale='min({side},iw)':-2"));
    }
    args.push("-progress".into());
    args.push("pipe:1".into());
    args.push("-nostats".into());
    args.push(part.display().to_string());
    args
}

/// 从 `-progress` 的一行里取毫秒时间戳。
#[must_use]
pub fn parse_progress_line(line: &str) -> Option<u64> {
    let (key, value) = line.split_once('=')?;
    let raw: u64 = value.trim().parse().ok()?;
    match key.trim() {
        // ffmpeg 的 out_time_ms 实际是微秒（历史坑），统一换算成毫秒。
        "out_time_us" | "out_time_ms" => Some(raw / 1000),
        _ => None,
    }
}

/// 从 `ffmpeg -i` 的 stderr 里读总时长（毫秒）。
#[must_use]
pub fn parse_duration_ms(stderr: &str) -> Option<u64> {
    let line = stderr
        .lines()
        .find(|line| line.trim_start().starts_with("Duration:"))?;
    let stamp = line.split("Duration:").nth(1)?.split(',').next()?.trim();
    let mut parts = stamp.split(':');
    let hours: u64 = parts.next()?.parse().ok()?;
    let minutes: u64 = parts.next()?.parse().ok()?;
    let seconds: f64 = parts.next()?.parse().ok()?;
    Some(((hours * 3600 + minutes * 60) * 1000) as u64 + (seconds * 1000.0) as u64)
}

/// 转码一个文件。`on_progress` 每收到一帧进度调一次。
pub fn transcode(
    input: &Path,
    output: &Path,
    options: &Options,
    cancel: &CancellationToken,
    on_progress: &mut dyn FnMut(Progress),
) -> Result<Outcome> {
    options.validate()?;
    check_paths(input, output)?;
    let located = component::locate(FFMPEG)?;
    let runner = StdRunner::default();
    let duration = probe_duration(&runner, &located.path, input);
    let part = part_path(output);
    let _ = std::fs::remove_file(&part);

    let mut progress = ProgressSink {
        duration_ms: duration,
        last_ms: 0,
    };
    let args = build_args(input, &part, options);
    let result = runner.run_streaming(
        &located.path,
        &args,
        cancel.clone(),
        &mut |line| progress.feed(line, on_progress),
    );

    match result {
        Ok(out) if out.success() => finish(&part, output, progress.last_ms),
        Ok(out) => {
            let _ = std::fs::remove_file(&part);
            let tail: String = out.stderr.chars().rev().take(400).collect();
            Err(NkError::new(3003).with_message(format!(
                "ffmpeg 退出码 {}：{}",
                out.code,
                tail.chars().rev().collect::<String>().trim()
            )))
        }
        Err(error) => {
            let _ = std::fs::remove_file(&part);
            Err(error)
        }
    }
}

/// 进度累积器：把行解析成 `Progress` 再回调。
struct ProgressSink {
    duration_ms: Option<u64>,
    last_ms: u64,
}

impl ProgressSink {
    fn feed(&mut self, line: &str, on_progress: &mut dyn FnMut(Progress)) {
        let Some(ms) = parse_progress_line(line) else {
            return;
        };
        self.last_ms = ms;
        let percent = self.duration_ms.filter(|total| *total > 0).map(|total| {
            let ratio = (ms as f64 / total as f64) * 100.0;
            ratio.clamp(0.0, 100.0) as u8
        });
        on_progress(Progress {
            out_time_ms: ms,
            percent,
        });
    }
}

fn check_paths(input: &Path, output: &Path) -> Result<()> {
    if input.as_os_str().is_empty() || output.as_os_str().is_empty() {
        return Err(crate::invalid_input("输入或输出路径为空"));
    }
    if !input.is_file() {
        return Err(crate::invalid_input(format!(
            "输入文件不存在：{}",
            input.display()
        )));
    }
    if input == output {
        return Err(crate::invalid_input("输入与输出是同一个文件"));
    }
    Ok(())
}

fn probe_duration(runner: &StdRunner, ffmpeg: &Path, input: &Path) -> Option<u64> {
    let args = vec![
        "-hide_banner".to_string(),
        "-i".to_string(),
        input.display().to_string(),
    ];
    let out = runner.run(ffmpeg, &args, Duration::from_secs(15), 128 * 1024).ok()?;
    parse_duration_ms(&out.stderr)
}

fn finish(part: &Path, output: &Path, out_time_ms: u64) -> Result<Outcome> {
    let bytes = std::fs::metadata(part).map_err(|error| {
        NkError::new(3003).with_message(format!("ffmpeg 没有产出文件：{error}"))
    })?;
    if bytes.len() == 0 {
        let _ = std::fs::remove_file(part);
        return Err(NkError::new(3003).with_message("ffmpeg 产出了 0 字节文件"));
    }
    std::fs::rename(part, output).map_err(|error| {
        let _ = std::fs::remove_file(part);
        NkError::new(4001).with_message(format!(
            "改名 {} → {} 失败：{error}",
            part.display(),
            output.display()
        ))
    })?;
    Ok(Outcome {
        output: output.to_path_buf(),
        bytes: bytes.len(),
        out_time_ms,
    })
}

/// 兼容旧入口：只转一次，不要进度。
pub fn transcode_simple(input: &str, output: &str, video_codec: &str) -> Result<Outcome> {
    let options = Options {
        video_codec: video_codec.to_string(),
        ..Options::default()
    };
    transcode(
        Path::new(input),
        Path::new(output),
        &options,
        &CancellationToken::new(),
        &mut |_| {},
    )
}

/// 旧入口 `convert_to_audio`：只留音轨。
pub fn convert_to_audio(input: &str, output: &str) -> Result<Outcome> {
    if input.is_empty() || output.is_empty() {
        return Err(crate::invalid_input("路径为空"));
    }
    let options = Options {
        audio_codec: "aac".to_string(),
        ..Options::default()
    };
    transcode(
        Path::new(input),
        Path::new(output),
        &options,
        &CancellationToken::new(),
        &mut |_| {},
    )
}

#[cfg(test)]
#[path = "transcode_tests.rs"]
mod tests;
