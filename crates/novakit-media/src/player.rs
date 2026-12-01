// SPDX-License-Identifier: Apache-2.0

//! 音视频播放（T-M5-02，T1）。
//!
//! 不自带解码器：**音频走系统 `afplay`**（可暂停/继续/改音量/跳转），
//! **视频交给系统播放器**（`open`），能力如实写在 `backend` 里，
//! 做不到的就返回 3003，不假装成功。

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;

use crate::Result;

/// 音频扩展名（走 `afplay`，支持暂停与跳转）。
pub const AUDIO_EXTS: &[&str] = &[
    "mp3", "wav", "m4a", "aac", "flac", "ogg", "opus", "aiff", "aif", "caf",
];
/// 视频扩展名（交给系统播放器）。
pub const VIDEO_EXTS: &[&str] = &[
    "mp4", "mov", "m4v", "mkv", "avi", "webm", "flv", "wmv", "mpg", "mpeg", "ts",
];
/// 默认音量。
pub const DEFAULT_VOLUME: u8 = 80;
/// 音量上限。
pub const MAX_VOLUME: u8 = 100;

/// 播放器类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Audio,
    Video,
}

impl Kind {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Audio => "audio",
            Self::Video => "video",
        }
    }
}

/// 一次播放的结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Playback {
    pub path: PathBuf,
    pub kind: Kind,
    /// `afplay` 或 `system-player`。
    pub backend: &'static str,
    /// 音频会话的进程号；视频交给系统播放器时为 `None`。
    pub pid: Option<u32>,
}

/// 当前会话状态。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    pub path: PathBuf,
    pub kind: Kind,
    pub paused: bool,
    pub volume: u8,
    pub offset_secs: u64,
}

struct Session {
    playback: Playback,
    child: Option<Child>,
    paused: bool,
    volume: u8,
    offset_secs: u64,
}

static CURRENT: Mutex<Option<Session>> = Mutex::new(None);

/// 按扩展名判断类型；不认识的扩展名返回 1001。
pub fn classify(path: &Path) -> Result<Kind> {
    let ext = path
        .extension()
        .and_then(|value| value.to_str())
        .map(str::to_lowercase)
        .ok_or_else(|| crate::invalid_input("文件没有扩展名，无法判断是音频还是视频"))?;
    if AUDIO_EXTS.contains(&ext.as_str()) {
        Ok(Kind::Audio)
    } else if VIDEO_EXTS.contains(&ext.as_str()) {
        Ok(Kind::Video)
    } else {
        Err(crate::invalid_input(format!("不支持的媒体扩展名：.{ext}")))
    }
}

/// 播放一个本地文件。
pub fn play(path: &Path, volume: u8) -> Result<Playback> {
    if path.as_os_str().is_empty() {
        return Err(crate::invalid_input("路径为空"));
    }
    if !path.is_file() {
        return Err(crate::invalid_input(format!(
            "文件不存在：{}",
            path.display()
        )));
    }
    let kind = classify(path)?;
    stop()?;
    let volume = clamp_volume(volume);
    let (playback, child) = match kind {
        Kind::Audio => {
            let child = spawn_afplay(path, volume, 0)?;
            (
                Playback {
                    path: path.to_path_buf(),
                    kind,
                    backend: "afplay",
                    pid: Some(child.id()),
                },
                Some(child),
            )
        }
        Kind::Video => {
            open_with_system(path)?;
            (
                Playback {
                    path: path.to_path_buf(),
                    kind,
                    backend: "system-player",
                    pid: None,
                },
                None,
            )
        }
    };
    let mut guard = lock()?;
    *guard = Some(Session {
        playback: playback.clone(),
        child,
        paused: false,
        volume,
        offset_secs: 0,
    });
    Ok(playback)
}

fn clamp_volume(volume: u8) -> u8 {
    volume.min(MAX_VOLUME)
}

fn spawn_afplay(path: &Path, volume: u8, offset_secs: u64) -> Result<Child> {
    let mut command = Command::new("/usr/bin/afplay");
    command
        .arg("-v")
        .arg(format!("{:.2}", f64::from(volume) / 100.0));
    if offset_secs > 0 {
        command.arg("-t").arg(offset_secs.to_string());
    }
    command
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| crate::component_missing(format!("无法启动 afplay：{error}")))
}

fn open_with_system(path: &Path) -> Result<()> {
    let status = Command::new("/usr/bin/open")
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|error| crate::component_missing(format!("无法调用 open：{error}")))?;
    if status.success() {
        Ok(())
    } else {
        Err(crate::component_missing(
            "系统播放器没能打开该文件".to_string(),
        ))
    }
}

/// 暂停：音频发 SIGSTOP；视频的系统播放器不受控 → 3003。
pub fn pause() -> Result<()> {
    let mut guard = lock()?;
    let session = guard
        .as_mut()
        .ok_or_else(|| crate::invalid_input("当前没有正在播放的音频"))?;
    if session.playback.kind != Kind::Audio || session.paused {
        return Err(unsupported(&session.playback));
    }
    let pid = session
        .playback
        .pid
        .ok_or_else(|| unsupported(&session.playback))?;
    signal(pid, "STOP")?;
    session.paused = true;
    Ok(())
}

/// 继续播放。
pub fn resume() -> Result<()> {
    let mut guard = lock()?;
    let session = guard
        .as_mut()
        .ok_or_else(|| crate::invalid_input("当前没有正在播放的音频"))?;
    if session.playback.kind != Kind::Audio || !session.paused {
        return Err(unsupported(&session.playback));
    }
    let pid = session
        .playback
        .pid
        .ok_or_else(|| unsupported(&session.playback))?;
    signal(pid, "CONT")?;
    session.paused = false;
    Ok(())
}

/// 停止：音频杀进程；视频请用户自己在播放器里关。
pub fn stop() -> Result<()> {
    let mut guard = lock()?;
    let Some(mut session) = guard.take() else {
        return Ok(());
    };
    if let Some(child) = session.child.as_mut() {
        let _ = child.kill();
        let _ = child.wait();
    }
    Ok(())
}

/// 跳转：`afplay` 不能中途 seek，按新起点重启进程。
pub fn seek(seconds: u64) -> Result<Status> {
    let mut guard = lock()?;
    let session = guard
        .as_mut()
        .ok_or_else(|| crate::invalid_input("当前没有正在播放的音频"))?;
    if session.playback.kind != Kind::Audio {
        return Err(unsupported(&session.playback));
    }
    if let Some(child) = session.child.as_mut() {
        let _ = child.kill();
        let _ = child.wait();
    }
    let child = spawn_afplay(&session.playback.path, session.volume, seconds)?;
    session.playback.pid = Some(child.id());
    session.child = Some(child);
    session.paused = false;
    session.offset_secs = seconds;
    Ok(status_of(session))
}

/// 改音量：同样靠重启进程生效。
pub fn set_volume(volume: u8) -> Result<Status> {
    let mut guard = lock()?;
    let session = guard
        .as_mut()
        .ok_or_else(|| crate::invalid_input("当前没有正在播放的音频"))?;
    if session.playback.kind != Kind::Audio {
        return Err(unsupported(&session.playback));
    }
    let volume = clamp_volume(volume);
    if let Some(child) = session.child.as_mut() {
        let _ = child.kill();
        let _ = child.wait();
    }
    let child = spawn_afplay(&session.playback.path, volume, session.offset_secs)?;
    session.playback.pid = Some(child.id());
    session.child = Some(child);
    session.volume = volume;
    session.paused = false;
    Ok(status_of(session))
}

/// 当前状态；没有会话就是 `None`。
pub fn status() -> Result<Option<Status>> {
    let guard = lock()?;
    Ok(guard.as_ref().map(status_of))
}

fn status_of(session: &Session) -> Status {
    Status {
        path: session.playback.path.clone(),
        kind: session.playback.kind,
        paused: session.paused,
        volume: session.volume,
        offset_secs: session.offset_secs,
    }
}

fn unsupported(playback: &Playback) -> novakit_core::error::NkError {
    novakit_core::error::NkError::new(3003).with_message(format!(
        "{} 播放器不支持该控制项（backend={}）",
        playback.kind.as_str(),
        playback.backend
    ))
}

fn signal(pid: u32, name: &str) -> Result<()> {
    let status = Command::new("/bin/kill")
        .arg(format!("-{name}"))
        .arg(pid.to_string())
        .status()
        .map_err(|error| crate::permission_denied().with_message(format!("发信号失败：{error}")))?;
    if !status.success() {
        return Err(crate::permission_denied()
            .with_message(format!("kill -{name} {pid} 失败（进程可能已结束）")));
    }
    Ok(())
}

fn lock() -> Result<std::sync::MutexGuard<'static, Option<Session>>> {
    CURRENT
        .lock()
        .map_err(|_| crate::invalid_input("播放器状态损坏，请重新播放"))
}

/// 兼容旧入口：只播放、不关心会话。
pub fn play_file(path: &str) -> Result<Playback> {
    play(Path::new(path), DEFAULT_VOLUME)
}

/// 兼容旧入口：停止当前播放。
pub fn stop_playback() -> Result<()> {
    let _ = play_stream("");
    stop()
}

/// 旧接口的 URL 播放：本地播放器不支持流，如实报 1001。
pub fn play_stream(url: &str) -> Result<Playback> {
    if url.is_empty() {
        return Err(crate::invalid_input("URL 为空"));
    }
    Err(crate::invalid_input(
        "当前只支持本地文件播放，不支持网络流".to_string(),
    ))
}

#[cfg(test)]
#[path = "player_tests.rs"]
mod tests;
