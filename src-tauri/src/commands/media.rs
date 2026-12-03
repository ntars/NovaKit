// SPDX-License-Identifier: Apache-2.0

//! media 域命令：`cmd_media_player`（T-M5-02）。
//!
//! 音频交给系统 `afplay`（可暂停/继续/跳转/改音量），视频交给系统播放器。
//! 能力差别如实写进 `capability`，不把「打不开控制项」说成成功。

use novakit_core::error::NkError;
use novakit_media::player::{self, Kind};
use serde::Serialize;

/// `cmd_media_player { path }` 的返回。
#[derive(Debug, Serialize)]
pub struct PlayerResult {
    pub path: String,
    pub kind: &'static str,
    /// `afplay` 或 `system-player`。
    pub backend: &'static str,
    /// 音频会话的进程号；系统播放器为 `null`。
    pub pid: Option<u32>,
    /// 该后端支持的控制项。
    pub capability: Vec<&'static str>,
}

/// `cmd_media_player { path }`：播放本地音视频。
#[tauri::command]
pub fn cmd_media_player(path: String) -> Result<PlayerResult, NkError> {
    if path.trim().is_empty() {
        return Err(NkError::new(1001).with_message("路径为空".to_string()));
    }
    let playback = player::play(std::path::Path::new(&path), player::DEFAULT_VOLUME)?;
    Ok(PlayerResult {
        path: playback.path.display().to_string(),
        kind: playback.kind.as_str(),
        backend: playback.backend,
        pid: playback.pid,
        capability: capability_of(playback.kind),
    })
}

/// 后端能力表：视频交给系统播放器后，控制项一律不支持。
fn capability_of(kind: Kind) -> Vec<&'static str> {
    match kind {
        Kind::Audio => vec!["play", "pause", "resume", "seek", "volume", "stop"],
        Kind::Video => vec!["play", "stop"],
    }
}

/// `cmd_media_transcode { path, output? }` 的返回。
#[derive(Debug, Serialize)]
pub struct TranscodeResult {
    pub input: String,
    pub output: String,
    pub bytes: u64,
    pub out_time_ms: u64,
    pub video_codec: &'static str,
    pub audio_codec: &'static str,
    pub duration_ms: u64,
}

/// `cmd_media_transcode { path, output? }`：把本地媒体转成 mpeg4 + aac。
///
/// 输出默认落在同目录 `<stem>-transcoded.<ext>`；中途失败或取消不会留下半个文件
/// （库层先写 `<stem>.part.<ext>`，成功才改名）。
#[tauri::command]
pub fn cmd_media_transcode(
    path: String,
    output: Option<String>,
) -> Result<TranscodeResult, NkError> {
    if path.trim().is_empty() {
        return Err(NkError::new(1001).with_message("路径为空".to_string()));
    }
    let input = std::path::PathBuf::from(&path);
    let target = match output {
        Some(custom) if !custom.trim().is_empty() => std::path::PathBuf::from(custom),
        _ => default_output(&input),
    };
    let options = novakit_media::transcode::Options::default();
    let started = std::time::Instant::now();
    let outcome = novakit_media::transcode::transcode(
        &input,
        &target,
        &options,
        &novakit_core::proc::cancel::CancellationToken::new(),
        &mut |_| {},
    )?;
    Ok(TranscodeResult {
        input: input.display().to_string(),
        output: outcome.output.display().to_string(),
        bytes: outcome.bytes,
        out_time_ms: outcome.out_time_ms,
        video_codec: "mpeg4",
        audio_codec: "aac",
        duration_ms: started.elapsed().as_millis() as u64,
    })
}

/// `<dir>/<stem>-transcoded.<ext>`；没有扩展名时补 `.mp4`。
fn default_output(input: &std::path::Path) -> std::path::PathBuf {
    let parent = input.parent().unwrap_or_else(|| std::path::Path::new("."));
    let stem = input
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("output");
    let ext = input
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("mp4");
    parent.join(format!("{stem}-transcoded.{ext}"))
}

/// `cmd_media_info { path }` 的返回。
#[derive(Debug, Serialize)]
pub struct MediaInfoResult {
    pub path: String,
    pub duration_secs: f64,
    pub bit_rate: u64,
    pub video_streams: Vec<VideoStreamInfo>,
    pub audio_streams: Vec<AudioStreamInfo>,
}

/// 视频流信息。
#[derive(Debug, Serialize)]
pub struct VideoStreamInfo {
    pub codec_name: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

/// 音频流信息。
#[derive(Debug, Serialize)]
pub struct AudioStreamInfo {
    pub codec_name: String,
    pub sample_rate: Option<u32>,
    pub channels: Option<u32>,
}

/// `cmd_media_info { path }`：读取媒体文件的时长/码率/分辨率/编码信息。
#[tauri::command]
pub fn cmd_media_info(path: String) -> Result<MediaInfoResult, NkError> {
    if path.trim().is_empty() {
        return Err(NkError::new(1001).with_message("路径为空".to_string()));
    }
    let info = novakit_media::info::media_info(std::path::Path::new(&path))?;
    Ok(MediaInfoResult {
        path: info.path,
        duration_secs: info.duration_secs,
        bit_rate: info.bit_rate,
        video_streams: info.video_streams.into_iter().map(|v| VideoStreamInfo {
            codec_name: v.codec_name,
            width: v.width,
            height: v.height,
        }).collect(),
        audio_streams: info.audio_streams.into_iter().map(|a| AudioStreamInfo {
            codec_name: a.codec_name,
            sample_rate: a.sample_rate,
            channels: a.channels,
        }).collect(),
    })
}
