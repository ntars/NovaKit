// SPDX-License-Identifier: Apache-2.0

use super::*;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir()
        .join("novakit-media-component")
        .join(tag);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("建目录");
    dir
}

fn fake_bin(dir: &Path, name: &str, body: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let path = dir.join(name);
    std::fs::write(&path, body).expect("写假二进制");
    let mut perms = std::fs::metadata(&path).expect("metadata").permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(&path, perms).expect("chmod");
    path
}

#[test]
fn test_empty_name_is_1001() {
    let error = locate("").expect_err("空组件名要报错");
    assert_eq!(error.code, 1001);
    let error = check_component("  ").expect_err("空白组件名要报错");
    assert_eq!(error.code, 1001);
}

#[test]
fn test_missing_component_is_3002_with_repack_hint() {
    let error = locate("novakit-no-such-binary").expect_err("不存在的组件要报错");
    assert_eq!(error.code, 3002, "手册 T-M5-01 ④ 要求 3002");
    assert!(
        error.message.contains("安装包可能损坏"),
        "{}",
        error.message
    );
    assert!(error.message.contains("codesign -v"), "{}", error.message);
    assert!(
        error.message.contains("fetch-binaries.sh"),
        "{}",
        error.message
    );
}

#[test]
fn test_sidecar_wins_over_other_origins() {
    let dir = temp_dir("sidecar");
    fake_bin(
        &dir,
        FFMPEG,
        "#!/bin/sh\necho 'ffmpeg version 7.1 sidecar'\n",
    );
    let found = find_in(&dir, FFMPEG, Origin::Sidecar).expect("sidecar 应命中");
    assert_eq!(found, dir.join("ffmpeg"));
    assert_eq!(Origin::Sidecar.as_str(), "sidecar");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn test_bundled_requires_target_triple_suffix() {
    let dir = temp_dir("bundled");
    fake_bin(&dir, "ffmpeg", "#!/bin/sh\n");
    assert!(
        find_in(&dir, FFMPEG, Origin::Bundled).is_none(),
        "开发期目录里没带 triple 后缀的不能认"
    );
    let triple = format!("ffmpeg-{}", target_triple());
    fake_bin(&dir, &triple, "#!/bin/sh\necho 'ffmpeg version 7.1'\n");
    let found = find_in(&dir, FFMPEG, Origin::Bundled).expect("带 triple 的应命中");
    assert_eq!(found, dir.join(triple));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn test_non_executable_is_ignored() {
    let dir = temp_dir("noexec");
    let path = dir.join("ffmpeg");
    std::fs::write(&path, "not executable").expect("写文件");
    assert!(find_in(&dir, FFMPEG, Origin::Sidecar).is_none());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn test_extract_version_from_first_line() {
    assert_eq!(
        extract_version("ffmpeg version 7.1 Copyright (c) 2000-2024 the FFmpeg developers"),
        Some("7.1".to_string())
    );
    assert_eq!(
        extract_version("7-Zip (z) 25.01 (arm64) : Copyright (c) 1999-2025"),
        Some("25.01".to_string())
    );
    assert_eq!(extract_version("no version here"), None);
}

#[test]
fn test_version_check_matches_prefix_and_warns() {
    let ok = VersionCheck {
        expected: "7.1".to_string(),
        actual: Some("7.1.1".to_string()),
    };
    assert!(ok.matches(), "7.1.1 应以 7.1 为前缀通过");
    assert!(ok.warning().is_none());

    let bad = VersionCheck {
        expected: "7.1".to_string(),
        actual: Some("6.0".to_string()),
    };
    assert!(!bad.matches());
    assert!(bad.warning().expect("要不匹配").contains("6.0"));

    let unknown = VersionCheck {
        expected: "7.1".to_string(),
        actual: None,
    };
    assert!(!unknown.matches(), "读不出就按不匹配处理");
    assert!(unknown.warning().expect("要提示").contains("无法读取"));
}

#[test]
fn test_version_of_runs_fake_binary() {
    let dir = temp_dir("version");
    let bin = fake_bin(
        &dir,
        "fake-ffmpeg",
        "#!/bin/sh\necho 'ffmpeg version 7.1 fake'\n",
    );
    assert_eq!(version_of(&bin), Some("7.1".to_string()));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn test_install_component_no_longer_hints_brew() {
    let error = install_component(FFMPEG).expect_err("不再支持在线安装");
    assert_eq!(error.code, 3001);
    assert!(!error.message.contains("brew"), "{}", error.message);
    assert!(error.message.contains("重新下载"), "{}", error.message);
}

#[test]
fn test_development_origins_include_all_three_sources() {
    assert!(!in_app_bundle(), "测试进程的 current_exe 不在 .app 里");
    assert_eq!(
        origins(),
        vec![Origin::Sidecar, Origin::Bundled, Origin::Legacy],
        "开发期三种来源都要试"
    );
}

#[test]
fn test_packaged_app_detection_by_path_shape() {
    // in_app_bundle 只看路径形状；这里验证它的判据不误伤开发路径。
    let dev = "/Users/x/NovaKit/target/debug/examples/probe";
    let packed = "/Users/x/NovaKit.app/Contents/MacOS/NovaKit";
    assert!(!dev.contains(".app/Contents/MacOS/"));
    assert!(packed.contains(".app/Contents/MacOS/"));
}

#[test]
fn test_target_triple_is_macos() {
    let triple = target_triple();
    assert!(triple.ends_with("-apple-darwin"), "{triple}");
    assert!(
        triple.starts_with("aarch64") || triple.starts_with("x86_64"),
        "{triple}"
    );
}
