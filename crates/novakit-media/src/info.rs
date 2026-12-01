// SPDX-License-Identifier: Apache-2.0

//! 媒体信息读取（T-M5-04，T2）：调随包 ffprobe，返回时长/码率/分辨率/编码。
//!
//! 硬规则：只认随包 ffprobe（`component::locate`），找不到就 3002，不猜用户装了什么。

use std::path::{Path, PathBuf};
use std::time::Duration;

use novakit_core::error::NkError;
use novakit_core::proc::runner::{Runner, StdRunner};
use serde::{Deserialize, Serialize};

use crate::component::{self, FFPROBE};
use crate::Result;

/// 视频流信息。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VideoStream {
    pub codec_name: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

/// 音频流信息。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioStream {
    pub codec_name: String,
    pub sample_rate: Option<u32>,
    pub channels: Option<u32>,
}

/// 媒体信息结果。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MediaInfoResult {
    pub path: String,
    pub duration_secs: f64,
    pub bit_rate: u64,
    pub video_streams: Vec<VideoStream>,
    pub audio_streams: Vec<AudioStream>,
}

/// 解析 ffprobe key=value 输出，提取媒体信息。
fn parse_ffprobe_output(output: &str) -> Result<MediaInfoResult> {
    let mut duration_secs: f64 = 0.0;
    let mut bit_rate: u64 = 0u64;

    // 当前正在解析的流信息
    let mut cur_codec_name: Option<String> = None;
    let mut cur_type: Option<String> = None;
    let mut cur_width: Option<u32> = None;
    let mut cur_height: Option<u32> = None;
    let mut cur_sample_rate: Option<u32> = None;
    let mut cur_channels: Option<u32> = None;

    let mut video_streams: Vec<VideoStream> = Vec::new();
    let mut audio_streams: Vec<AudioStream> = Vec::new();

    for line in output.lines() {
        // 处理 section 头/尾
        if line == "[STREAM]" {
            // 保存前一个流（如果有）
            save_stream(&mut video_streams, &mut audio_streams,
                cur_codec_name.take(), cur_type.take(),
                cur_width.take(), cur_height.take(),
                cur_sample_rate.take(), cur_channels.take());
            continue;
        }
        if line == "[/STREAM]" || line == "[FORMAT]" {
            // 保存当前流（如果有）
            save_stream(&mut video_streams, &mut audio_streams,
                cur_codec_name.take(), cur_type.take(),
                cur_width.take(), cur_height.take(),
                cur_sample_rate.take(), cur_channels.take());
            continue;
        }

        let Some((key, value)) = line.split_once('=') else { continue };

        match key {
            "duration" => {
                if let Ok(d) = value.parse::<f64>() {
                    duration_secs = d;
                }
            }
            "bit_rate" => {
                if let Ok(b) = value.parse::<u64>() {
                    bit_rate = b;
                }
            }
            "codec_name" => {
                cur_codec_name = Some(value.to_string());
            }
            "codec_type" => {
                cur_type = Some(value.to_string());
            }
            "width" => {
                if let Ok(w) = value.parse::<u32>() {
                    cur_width = Some(w);
                }
            }
            "height" => {
                if let Ok(h) = value.parse::<u32>() {
                    cur_height = Some(h);
                }
            }
            "sample_rate" => {
                if let Ok(s) = value.parse::<u32>() {
                    cur_sample_rate = Some(s);
                }
            }
            "channels" => {
                if let Ok(c) = value.parse::<u32>() {
                    cur_channels = Some(c);
                }
            }
            _ => {}
        }
    }

    Ok(MediaInfoResult {
        path: String::new(), // 由调用者填充
        duration_secs,
        bit_rate,
        video_streams,
        audio_streams,
    })
}

/// 保存当前流到对应列表。
fn save_stream(
    video_streams: &mut Vec<VideoStream>,
    audio_streams: &mut Vec<AudioStream>,
    codec_name: Option<String>,
    codec_type: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
    sample_rate: Option<u32>,
    channels: Option<u32>,
) {
    if let (Some(ct), Some(cn)) = (codec_type, codec_name) {
        match ct.as_str() {
            "video" => {
                video_streams.push(VideoStream {
                    codec_name: cn,
                    width,
                    height,
                });
            }
            "audio" => {
                audio_streams.push(AudioStream {
                    codec_name: cn,
                    sample_rate,
                    channels,
                });
            }
            _ => {}
        }
    }
}

/// 获取媒体信息（T-M5-04）。
pub fn media_info(path: &Path) -> Result<MediaInfoResult> {
    let located = component::locate(FFPROBE)?;

    // 调用 ffprobe -show_format -show_streams
    let args: Vec<String> = ["-v", "quiet", "-show_format", "-show_streams", path.to_string_lossy().as_ref()]
        .iter()
        .map(|s| s.to_string())
        .collect();

    let output = StdRunner::default().run(
        &located.path,
        &args,
        Duration::from_secs(15),
        128 * 1024,
    )?.stdout;

    let mut result = parse_ffprobe_output(&output)?;
    result.path = path.to_string_lossy().to_string();
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_ffprobe_output() {
        let sample = r#"
[STREAM]
index=0
codec_name=mpeg4
codec_type=video
width=320
height=240
[/STREAM]
[STREAM]
index=1
codec_name=aac
codec_type=audio
sample_rate=44100
channels=1
[/STREAM]
[FORMAT]
duration=1.000000
bit_rate=241016
[/FORMAT]
"#;

        let result = parse_ffprobe_output(sample).unwrap();
        assert_eq!(result.duration_secs, 1.0);
        assert_eq!(result.bit_rate, 241016);
        assert_eq!(result.video_streams.len(), 1);
        assert_eq!(result.video_streams[0].codec_name, "mpeg4");
        assert_eq!(result.video_streams[0].width, Some(320));
        assert_eq!(result.video_streams[0].height, Some(240));
        assert_eq!(result.audio_streams.len(), 1);
        assert_eq!(result.audio_streams[0].codec_name, "aac");
        assert_eq!(result.audio_streams[0].sample_rate, Some(44100));
        assert_eq!(result.audio_streams[0].channels, Some(1));
    }

    #[test]
    fn test_media_info_real_clip() {
        let clip = PathBuf::from("/tmp/nkmedia/clip.mp4");
        if !clip.exists() {
            eprintln!("跳过：测试文件不存在");
            return;
        }

        let result = media_info(&clip).unwrap();
        assert!(!result.video_streams.is_empty());
        assert_eq!(result.video_streams[0].codec_name, "mpeg4");
        assert_eq!(result.audio_streams[0].codec_name, "aac");
    }
}
