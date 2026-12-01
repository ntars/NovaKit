// SPDX-License-Identifier: Apache-2.0

use super::*;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join("novakit-media-player").join(tag);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("建目录");
    dir
}

#[test]
fn test_classify_audio_and_video() {
    assert_eq!(classify(Path::new("/tmp/a.mp3")).expect("mp3"), Kind::Audio);
    assert_eq!(
        classify(Path::new("/tmp/a.M4A")).expect("大写扩展名"),
        Kind::Audio
    );
    assert_eq!(classify(Path::new("/tmp/a.mp4")).expect("mp4"), Kind::Video);
    assert_eq!(classify(Path::new("/tmp/a.mkv")).expect("mkv"), Kind::Video);
    assert_eq!(Kind::Audio.as_str(), "audio");
    assert_eq!(Kind::Video.as_str(), "video");
}

#[test]
fn test_classify_rejects_unknown_and_missing_extension() {
    let error = classify(Path::new("/tmp/a.txt")).expect_err("txt 不是媒体");
    assert_eq!(error.code, 1001);
    assert!(
        error.message.contains("不支持的媒体扩展名"),
        "{}",
        error.message
    );

    let error = classify(Path::new("/tmp/noext")).expect_err("没扩展名要拒");
    assert_eq!(error.code, 1001);
}

#[test]
fn test_play_rejects_empty_and_missing_path() {
    let error = play(Path::new(""), DEFAULT_VOLUME).expect_err("空路径要拒");
    assert_eq!(error.code, 1001);

    let error =
        play(Path::new("/tmp/novakit-does-not-exist.mp3"), DEFAULT_VOLUME).expect_err("不存在要拒");
    assert_eq!(error.code, 1001);
    assert!(error.message.contains("文件不存在"), "{}", error.message);
}

#[test]
fn test_play_stream_reports_unsupported() {
    let error = play_stream("").expect_err("空 URL 要拒");
    assert_eq!(error.code, 1001);
    let error = play_stream("https://example.com/a.mp3").expect_err("流不支持");
    assert_eq!(error.code, 1001);
    assert!(error.message.contains("本地文件"), "{}", error.message);
}

#[test]
fn test_controls_without_session_are_1001() {
    stop().expect("没有会话时停止是幂等的");
    let errors = [
        pause().err(),
        resume().err(),
        seek(1).err(),
        set_volume(50).err(),
    ];
    for error in errors {
        let error = error.expect("没有会话时控制项要报错");
        assert_eq!(error.code, 1001);
    }
    assert!(status().expect("读状态不报错").is_none());
}

#[test]
fn test_volume_clamps_to_max() {
    assert_eq!(clamp_volume(0), 0);
    assert_eq!(clamp_volume(150), MAX_VOLUME);
    assert_eq!(clamp_volume(80), 80);
}

#[test]
fn test_pause_resume_seek_volume_on_real_audio() {
    let dir = temp_dir("controls");
    let wav = dir.join("tone.wav");
    // 1 秒 8kHz 静音 WAV：不依赖外部编码器，也不吵。
    let mut bytes = Vec::new();
    let sample_rate = 8000u32;
    let data_len = sample_rate; // 1 秒 8-bit 单声道
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&sample_rate.to_le_bytes());
    bytes.extend_from_slice(&sample_rate.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&8u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_len.to_le_bytes());
    bytes.extend_from_slice(&vec![128u8; data_len as usize]);
    std::fs::write(&wav, &bytes).expect("写 wav");

    let playback = play(&wav, 10).expect("真机播放");
    assert_eq!(playback.kind, Kind::Audio);
    assert_eq!(playback.backend, "afplay");
    assert!(playback.pid.is_some(), "音频会话要有进程号");

    let state = status().expect("状态").expect("有会话");
    assert!(!state.paused);
    assert_eq!(state.volume, 10);

    pause().expect("暂停");
    assert!(status().expect("状态").expect("会话").paused);
    resume().expect("继续");
    assert!(!status().expect("状态").expect("会话").paused);

    let state = seek(0).expect("跳转");
    assert_eq!(state.offset_secs, 0);
    let state = set_volume(55).expect("改音量");
    assert_eq!(state.volume, 55);

    stop().expect("停止");
    assert!(status().expect("状态").is_none(), "停止后会话要清空");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn test_status_is_none_after_stop_is_idempotent() {
    stop().expect("第一次");
    stop().expect("第二次仍然成功");
    assert!(status().expect("状态").is_none());
}
