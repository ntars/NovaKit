// SPDX-License-Identifier: Apache-2.0

//! `capture.rs`（T-M4-06）：屏幕截图 + 标注落盘。
//!
//! 截屏这一步不自己实现窗口合成——macOS 已经给了 `screencapture`，直接调它比引
//! `CGWindowListCreateImage`（要 core-graphics + objc2，过 §7 审批）稳得多。
//! 截图落到临时文件后，标注在内存里画，再编码回 png 写到目标路径。

use crate::annotate::{self, Annotation};
use crate::{Result, invalid_input};
use image::{DynamicImage, ImageFormat, RgbaImage};
use novakit_core::proc::runner::Runner;
use serde::Serialize;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// 单次截图命令的超时。
pub const CAPTURE_TIMEOUT: Duration = Duration::from_secs(30);
/// 截图原始字节上限。
pub const MAX_CAPTURE_BYTES: u64 = 512 * 1024 * 1024;
/// 同一目标名最多尝试的后缀序号。
const MAX_SUFFIX: u32 = 999;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CaptureResult {
    pub path: String,
    pub bytes: usize,
    pub width: u32,
    pub height: u32,
    pub annotations: usize,
}

/// 系统截屏工具。
#[must_use]
pub fn screencapture_binary() -> Option<PathBuf> {
    let candidates = ["/usr/sbin/screencapture", "/usr/bin/screencapture"];
    candidates
        .iter()
        .map(PathBuf::from)
        .find(|path| path.is_file())
}

/// 用系统默认截屏工具抓一张，再叠加标注。
pub fn capture(
    runner: &dyn Runner,
    target: &Path,
    annotations: &[Annotation],
) -> Result<CaptureResult> {
    let bin = screencapture_binary()
        .ok_or_else(|| crate::not_found("找不到系统截屏工具 screencapture（仅 macOS）"))?;
    capture_with(runner, &bin, target, annotations)
}

/// 同上，但显式指定截屏工具——留给测试注入假脚本。
pub fn capture_with(
    runner: &dyn Runner,
    bin: &Path,
    target: &Path,
    annotations: &[Annotation],
) -> Result<CaptureResult> {
    let destination = unique_target(target);
    let temp = temp_path(&destination);
    let args: Vec<String> = vec![
        "-x".to_string(),
        "-t".to_string(),
        "png".to_string(),
        temp.to_string_lossy().into_owned(),
    ];
    let output = runner.run(bin, &args, CAPTURE_TIMEOUT, MAX_CAPTURE_BYTES as usize)?;
    if !output.success() {
        let stderr: String = output.stderr.chars().take(300).collect();
        return Err(crate::NkError::new(4001)
            .with_message(format!("截屏失败（退出码 {}）：{stderr}", output.code)));
    }
    let raw = std::fs::read(&temp).map_err(|error| {
        crate::invalid_input(format!("截屏没有产出图片 {}：{error}", temp.display()))
    })?;
    std::fs::remove_file(&temp).ok();
    if raw.is_empty() {
        return Err(crate::invalid_input(
            "截屏产出为空文件：可能缺少「屏幕录制」权限",
        ));
    }

    let decoded = image::load_from_memory(&raw)
        .map_err(|error| crate::invalid_input(format!("截屏结果无法解码：{error}")))?;
    let mut canvas = decoded.to_rgba8();
    let count = annotate::apply(&mut canvas, annotations)?;
    let bytes = encode_png(&canvas)?;
    std::fs::write(&destination, &bytes).map_err(|error| {
        crate::invalid_input(format!("写入 {} 失败：{error}", destination.display()))
    })?;
    Ok(CaptureResult {
        path: destination.to_string_lossy().into_owned(),
        bytes: bytes.len(),
        width: canvas.width(),
        height: canvas.height(),
        annotations: count,
    })
}

fn encode_png(image: &RgbaImage) -> Result<Vec<u8>> {
    let mut out = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(image.clone())
        .write_to(&mut out, ImageFormat::Png)
        .map_err(|error| invalid_input(format!("标注后编码失败：{error}")))?;
    Ok(out.into_inner())
}

/// 目标已存在就退到 `-1`、`-2`……**绝不覆盖用户已有的截图**。
#[must_use]
pub fn unique_target(target: &Path) -> PathBuf {
    if !target.exists() {
        return target.to_path_buf();
    }
    let parent = target.parent().map_or_else(PathBuf::new, Path::to_path_buf);
    let stem = target
        .file_stem()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "capture".to_string());
    let extension = target
        .extension()
        .map(|ext| ext.to_string_lossy().into_owned())
        .unwrap_or_else(|| "png".to_string());
    for index in 1..=MAX_SUFFIX {
        let candidate = parent.join(format!("{stem}-{index}.{extension}"));
        if !candidate.exists() {
            return candidate;
        }
    }
    parent.join(format!("{stem}-{}.{extension}", now_millis()))
}

/// 毫秒时间戳，只用来给临时文件取不撞的名字。
fn now_millis() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis())
}

fn temp_path(target: &Path) -> PathBuf {
    let parent = target.parent().map_or_else(PathBuf::new, Path::to_path_buf);
    parent.join(format!(".novakit-capture-{}.png", now_millis()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;
    use novakit_core::proc::runner::ProcOutput;
    use std::os::unix::fs::PermissionsExt;

    /// 假截屏工具：把第一张环境变量指定的 png 复制到最后一个参数。
    fn fake_bin(dir: &Path, fixture: &Path) -> PathBuf {
        let script = dir.join("fake-screencapture.sh");
        std::fs::write(
            &script,
            format!(
                "#!/bin/sh\nfor arg in \"$@\"; do last=\"$arg\"; done\ncp \"{}\" \"$last\"\n",
                fixture.display()
            ),
        )
        .expect("写脚本");
        let mut perms = std::fs::metadata(&script).expect("stat").permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&script, perms).expect("chmod");
        script
    }

    struct RealRunner(novakit_core::proc::runner::StdRunner);

    impl Runner for RealRunner {
        fn run(
            &self,
            bin: &Path,
            args: &[String],
            timeout: Duration,
            max_bytes: usize,
        ) -> Result<ProcOutput> {
            self.0.run(bin, args, timeout, max_bytes)
        }

        fn run_streaming(
            &self,
            bin: &Path,
            args: &[String],
            cancel: novakit_core::proc::cancel::CancellationToken,
            on_line: &mut dyn FnMut(&str),
        ) -> Result<ProcOutput> {
            self.0.run_streaming(bin, args, cancel, on_line)
        }
    }

    fn fixture_png(dir: &Path) -> PathBuf {
        let path = dir.join("screen.png");
        let mut image = RgbaImage::from_pixel(64, 48, Rgba([240, 240, 240, 255]));
        for y in 0..8 {
            for x in 0..8 {
                image.put_pixel(x, y, Rgba([10, 20, 30, 255]));
            }
        }
        image.save(&path).expect("写夹具");
        path
    }

    #[test]
    fn test_capture_applies_annotations_and_writes_png() {
        let dir = std::env::temp_dir().join(format!("novakit-capture-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("建目录");
        let fixture = fixture_png(&dir);
        let bin = fake_bin(&dir, &fixture);
        let target = dir.join("out.png");
        std::fs::remove_file(&target).ok();

        let runner = RealRunner(novakit_core::proc::runner::StdRunner::default());
        let result = capture_with(
            &runner,
            &bin,
            &target,
            &[
                Annotation::Rect {
                    x: 2,
                    y: 2,
                    width: 20,
                    height: 10,
                    color: [255, 0, 0, 255],
                    thickness: 1,
                },
                Annotation::Mosaic {
                    x: 0,
                    y: 0,
                    width: 8,
                    height: 8,
                    block: 4,
                },
            ],
        )
        .expect("假截屏应成功");

        assert_eq!(result.width, 64);
        assert_eq!(result.height, 48);
        assert_eq!(result.annotations, 2);
        assert!(result.bytes > 0);
        let written = image::open(&target).expect("产物应是图").to_rgba8();
        assert_eq!(
            written.get_pixel(15, 2).0,
            [255, 0, 0, 255],
            "矩形框应真的落在图上（取马赛克区之外的边上一点）"
        );
        assert_ne!(
            written.get_pixel(0, 0).0,
            [10, 20, 30, 255],
            "马赛克应遮住原像素"
        );
        assert!(target.exists());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn test_capture_never_overwrites_existing_file() {
        let dir = std::env::temp_dir().join(format!("novakit-capture-u-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("建目录");
        let target = dir.join("shot.png");
        std::fs::write(&target, b"keep me").expect("占位");
        let next = unique_target(&target);
        assert_eq!(next.file_name().unwrap(), "shot-1.png");
        std::fs::write(&next, b"second").expect("占位");
        assert_eq!(
            unique_target(&target).file_name().unwrap(),
            std::ffi::OsStr::new("shot-2.png")
        );
        assert_eq!(std::fs::read(&target).unwrap(), b"keep me");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn test_missing_binary_is_reported_not_faked() {
        struct Failing;
        impl Runner for Failing {
            fn run(
                &self,
                _bin: &Path,
                _args: &[String],
                _timeout: Duration,
                _max_bytes: usize,
            ) -> Result<ProcOutput> {
                Ok(ProcOutput {
                    code: 1,
                    stdout: String::new(),
                    stderr: "screencapture: cannot run".to_string(),
                    truncated: false,
                })
            }

            fn run_streaming(
                &self,
                _bin: &Path,
                _args: &[String],
                _cancel: novakit_core::proc::cancel::CancellationToken,
                _on_line: &mut dyn FnMut(&str),
            ) -> Result<ProcOutput> {
                unreachable!()
            }
        }

        let err = capture_with(
            &Failing,
            Path::new("/usr/sbin/screencapture"),
            Path::new("/tmp/never.png"),
            &[],
        )
        .expect_err("失败必须报出来");
        assert_eq!(err.code, 4001);
        assert!(err.message.contains("截屏失败"), "{}", err.message);
        assert!(err.message.contains("cannot run"), "{}", err.message);
    }
}
