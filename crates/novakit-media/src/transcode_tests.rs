// SPDX-License-Identifier: Apache-2.0

use super::*;
use novakit_core::proc::runner::StdRunner;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join("novakit-media-transcode").join(tag);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("建目录");
    dir
}

/// 用随包 ffmpeg 造一个 1 秒的测试片（mpeg4 + aac）。
fn make_clip(dir: &Path) -> PathBuf {
    let ffmpeg = component::locate(FFMPEG).expect("随包 ffmpeg").path;
    let out = dir.join("src.mp4");
    let args: Vec<String> = [
        "-y", "-hide_banner", "-loglevel", "error",
        "-f", "lavfi", "-i", "testsrc=duration=1:size=160x120:rate=10",
        "-f", "lavfi", "-i", "sine=frequency=440:duration=1",
        "-c:v", "mpeg4", "-c:a", "aac", "-shortest",
    ]
    .iter()
    .map(|s| (*s).to_string())
    .chain(std::iter::once(out.display().to_string()))
    .collect();
    let result = StdRunner::default()
        .run(&ffmpeg, &args, Duration::from_secs(60), 64 * 1024)
        .expect("生成测试片");
    assert!(result.success(), "ffmpeg 生成失败：{}", result.stderr);
    out
}

#[test]
fn test_parse_progress_line_units() {
    assert_eq!(parse_progress_line("out_time_ms=1500000"), Some(1500), "ms 实为微秒");
    assert_eq!(parse_progress_line("out_time_us=2500000"), Some(2500));
    assert_eq!(parse_progress_line("out_time=00:00:01.5"), None);
    assert_eq!(parse_progress_line("frame=42"), None);
    assert_eq!(parse_progress_line("progress=continue"), None);
}

#[test]
fn test_parse_duration_from_stderr() {
    let stderr = "  Duration: 00:00:01.00, start: 0.000000, bitrate: 123 kb/s";
    assert_eq!(parse_duration_ms(stderr), Some(1000));
    let stderr = "Duration: 01:02:03.50, start: 0";
    assert_eq!(parse_duration_ms(stderr), Some(3_723_500));
    assert_eq!(parse_duration_ms("no duration here"), None);
}

#[test]
fn test_build_args_shape() {
    let options = Options {
        max_side: Some(640),
        ..Options::default()
    };
    let args = build_args(Path::new("/tmp/in.mp4"), Path::new("/tmp/out.part.mp4"), &options);
    let joined = args.join(" ");
    assert!(joined.contains("-progress pipe:1"), "{joined}");
    assert!(joined.contains("-c:v mpeg4"), "{joined}");
    assert!(joined.contains("-c:a aac"), "{joined}");
    assert!(joined.contains("-q:v 4"), "{joined}");
    assert!(joined.contains("-vf scale='min(640,iw)':-2"), "{joined}");
    assert!(args.last().expect("末项").ends_with(".part.mp4"), "临时输出要保留扩展名");

    let no_audio = Options {
        audio_codec: "none".to_string(),
        ..Options::default()
    };
    let args = build_args(Path::new("/in.mp4"), Path::new("/out.mp4.part"), &no_audio);
    assert!(args.join(" ").contains("-an"), "audio=none 要加 -an");
}

#[test]
fn test_part_path_appends_suffix() {
    assert_eq!(
        part_path(Path::new("/tmp/a.mp4")),
        PathBuf::from("/tmp/a.part.mp4"),
        "扩展名必须保留，否则 ffmpeg 认不出封装格式"
    );
    assert_eq!(
        part_path(Path::new("/tmp/noext")),
        PathBuf::from("/tmp/noext.part")
    );
}

#[test]
fn test_options_validate_rejects_unsupported() {
    let bad_video = Options {
        video_codec: "libx264".to_string(),
        ..Options::default()
    };
    let error = bad_video.validate().expect_err("GPL 编码器要拒");
    assert_eq!(error.code, 1001);
    assert!(error.message.contains("LGPL"), "{}", error.message);

    let bad_audio = Options {
        audio_codec: "mp3".to_string(),
        ..Options::default()
    };
    assert_eq!(bad_audio.validate().expect_err("mp3 编码器不存在").code, 1001);

    let bad_quality = Options {
        quality: 99,
        ..Options::default()
    };
    assert_eq!(bad_quality.validate().expect_err("质量越界").code, 1001);
}

#[test]
fn test_check_paths_rejects_missing_and_same() {
    let error = check_paths(Path::new("/tmp/nope.mp4"), Path::new("/tmp/out.mp4"))
        .expect_err("输入不存在要拒");
    assert_eq!(error.code, 1001);
    let dir = temp_dir("same");
    let same = dir.join("a.mp4");
    std::fs::write(&same, b"x").expect("写文件");
    let error = check_paths(&same, &same).expect_err("同一路径要拒");
    assert!(error.message.contains("同一个文件"), "{}", error.message);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn test_transcode_real_clip_reports_progress_and_renames() {
    let dir = temp_dir("real");
    let input = make_clip(&dir);
    let output = dir.join("out.mp4");
    let mut frames = 0usize;
    let mut last_percent = None;
    let outcome = transcode(
        &input,
        &output,
        &Options::default(),
        &CancellationToken::new(),
        &mut |progress| {
            frames += 1;
            last_percent = progress.percent;
        },
    )
    .expect("真机转码");

    assert!(outcome.bytes > 0, "产出不能是空文件");
    assert!(output.is_file(), "成功后应有正式输出");
    assert!(!part_path(&output).exists(), "成功后 .part 要消失");
    assert!(frames > 0, "至少要收到一帧进度");
    assert!(last_percent.is_some(), "能探到时长就该有百分比");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn test_cancel_leaves_no_part_file() {
    let dir = temp_dir("cancel");
    let input = make_clip(&dir);
    let output = dir.join("cancelled.mp4");
    let cancel = CancellationToken::new();
    cancel.cancel();

    let error = transcode(
        &input,
        &output,
        &Options::default(),
        &cancel,
        &mut |_| {},
    )
    .expect_err("已取消要报错");
    assert_eq!(error.code, 1007, "取消码应为 1007，实际 {}", error.code);
    assert!(!part_path(&output).exists(), "取消后不能留下 .part");
    assert!(!output.exists(), "取消后不能留下正式输出");
    std::fs::remove_dir_all(&dir).ok();
}
