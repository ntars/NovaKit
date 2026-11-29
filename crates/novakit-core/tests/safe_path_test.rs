// SPDX-License-Identifier: Apache-2.0

//! C0.7 验收：`cargo test -p novakit-core --test safe_path_test`
//!
//! 覆盖手册 18.4 七步链的关键分支：形态、`..` 折叠、组件级前缀、符号链接逃逸、
//! 读写分叉的存在性检查，以及 SafeFs 的读上限 / 原子写 / 临时目录 / 废纸篓。

use novakit_core::fs::safe_fs::{RealFs, SafeFs};
use novakit_core::fs::safe_path::{Mode, SafePath, check_segment, is_inside, resolve_checked};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let path =
            std::env::temp_dir().join(format!("novakit-fs-{tag}-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&path).expect("创建临时目录");
        // macOS 的 /var 是 /private/var 的软链，先真实化，避免测试自己踩第 5 步。
        Self(path.canonicalize().expect("真实化临时目录"))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        if let Err(err) = std::fs::remove_dir_all(&self.0) {
            eprintln!("清理临时目录失败 {}: {err}", self.0.display());
        }
    }
}

fn fs_fixture(tag: &str) -> (TempDir, PathBuf) {
    let dir = TempDir::new(tag);
    let root = dir.path().join("root");
    std::fs::create_dir_all(&root).expect("建工作根");
    let root = root.canonicalize().expect("真实化工作根");
    (dir, root)
}

#[test]
fn test_relative_path_stays_inside() {
    let (_dir, root) = fs_fixture("inside");
    std::fs::create_dir_all(root.join("a")).expect("建子目录");
    let resolved = resolve_checked(&root, "a/b.txt", Mode::Write).expect("应通过");
    assert_eq!(resolved, root.join("a").join("b.txt"));
}

#[test]
fn test_dotdot_escape_is_rejected() {
    let (_dir, root) = fs_fixture("dotdot");
    let err = resolve_checked(&root, "../../etc/passwd", Mode::Read).expect_err("应拒绝");
    assert_eq!(err.code, 1002);
    assert_eq!(err.name, "PATH_ESCAPE");
}

#[test]
fn test_absolute_outside_is_rejected() {
    let (_dir, root) = fs_fixture("absolute");
    let err = resolve_checked(&root, "/etc/hosts", Mode::Read).expect_err("应拒绝");
    assert_eq!(err.code, 1002);
}

#[test]
fn test_tilde_outside_is_rejected() {
    let (_dir, root) = fs_fixture("tilde");
    let err = resolve_checked(&root, "~/secret.txt", Mode::Read).expect_err("应拒绝");
    assert_eq!(err.code, 1002);
    assert!(err.message.contains("不在允许范围内"));
}

#[test]
fn test_prefix_trap_uses_components() {
    // root = .../a，兄弟目录 .../ab 不能被当成在 root 内。
    let (_dir, root) = fs_fixture("prefix");
    let sibling = root.with_file_name("ab");
    std::fs::create_dir_all(&sibling).expect("建兄弟目录");
    assert!(!SafePath::is_inside(&root, &sibling.join("x")));
    let err = resolve_checked(&root, "../ab/x", Mode::Read).expect_err("应拒绝");
    assert_eq!(err.code, 1002);
}

#[test]
fn test_is_inside_componentwise() {
    assert!(is_inside(Path::new("/a/b"), Path::new("/a/b")));
    assert!(is_inside(Path::new("/a/b"), Path::new("/a/b/c")));
    assert!(!is_inside(Path::new("/a/b"), Path::new("/a/bc")));
    assert!(!is_inside(Path::new("/a/b"), Path::new("/a")));
    assert!(!is_inside(Path::new("/a/b"), Path::new("/a/b/../c")));
}

#[cfg(unix)]
#[test]
fn test_symlink_escape_is_rejected() {
    use std::os::unix::fs::symlink;
    let (dir, root) = fs_fixture("symlink");
    let outside = dir.path().join("outside");
    std::fs::create_dir_all(&outside).expect("建外部目录");
    std::fs::write(outside.join("secret.txt"), b"secret").expect("写外部文件");
    symlink(&outside, root.join("link")).expect("建软链");

    let err = resolve_checked(&root, "link/secret.txt", Mode::Read).expect_err("应拒绝");
    assert_eq!(err.code, 1002);
    assert!(err.message.contains("符号链接"));
}

#[test]
fn test_read_missing_file_is_1003() {
    let (_dir, root) = fs_fixture("missing");
    let err = resolve_checked(&root, "nope.txt", Mode::Read).expect_err("应 1003");
    assert_eq!(err.code, 1003);
    assert_eq!(err.name, "NOT_FOUND");
}

#[test]
fn test_write_allows_new_file_but_requires_parent() {
    let (_dir, root) = fs_fixture("writeparent");
    let ok = resolve_checked(&root, "new.txt", Mode::Write).expect("新建文件应允许");
    assert_eq!(ok, root.join("new.txt"));
    let err = resolve_checked(&root, "no-such-dir/new.txt", Mode::Write).expect_err("父目录缺失");
    assert_eq!(err.code, 1003);
}

#[test]
fn test_shape_rejections() {
    let (_dir, root) = fs_fixture("shape");
    for bad in ["", "a\0b", "line\nbreak"] {
        let err = resolve_checked(&root, bad, Mode::Read).expect_err("形态非法应拒绝");
        assert_eq!(err.code, 1001, "输入 {bad:?} 应报 1001");
        assert_eq!(err.name, "INVALID_INPUT");
    }
    let long = "a".repeat(1025);
    let err = resolve_checked(&root, &long, Mode::Read).expect_err("超长应拒绝");
    assert_eq!(err.code, 1001);
}

#[test]
fn test_check_segment_rules() {
    assert!(check_segment("normal.txt").is_ok());
    for bad in ["", ".", "..", "a/b", "a\\b", "a\0b"] {
        assert!(check_segment(bad).is_err(), "{bad:?} 应被拒绝");
    }
    assert!(check_segment(&"x".repeat(256)).is_err());
    assert!(check_segment(&"x".repeat(255)).is_ok());
}

fn real_fs(tag: &str, max_read_bytes: u64) -> (TempDir, RealFs) {
    let dir = TempDir::new(tag);
    let root = dir.path().join("root");
    let temp = dir.path().join("cache");
    let trash = dir.path().join("trash");
    std::fs::create_dir_all(&root).expect("建工作根");
    std::fs::create_dir_all(&temp).expect("建缓存根");
    let root = root.canonicalize().expect("真实化工作根");
    let fs = RealFs::new(root, temp, trash, max_read_bytes);
    (dir, fs)
}

#[test]
fn test_safe_fs_read_respects_limit() {
    let (_dir, fs) = real_fs("readlimit", 16);
    let path = fs.root().join("big.txt");
    std::fs::write(&path, vec![b'a'; 32]).expect("写测试文件");

    let err = fs.read_bytes(&path, 8).expect_err("应超限");
    assert_eq!(err.code, 1004);
    assert_eq!(err.name, "TOO_LARGE");

    let err = fs
        .read_bytes(&path, 1024)
        .expect_err("仍受实例上限 16 约束");
    assert_eq!(err.code, 1004);

    assert_eq!(
        fs.read_bytes(Path::new("/etc/hosts"), 1024)
            .unwrap_err()
            .code,
        1002
    );
}

#[test]
fn test_safe_fs_write_atomic_leaves_no_tmp() {
    let (_dir, fs) = real_fs("writeatomic", 1024);
    let target = fs.root().join("out.txt");
    fs.write_atomic(&target, b"hello").expect("原子写");
    assert_eq!(std::fs::read(&target).expect("读回"), b"hello");

    let leftovers: Vec<String> = std::fs::read_dir(fs.root())
        .expect("读目录")
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|name| name.contains(".tmp"))
        .collect();
    assert!(leftovers.is_empty(), "不应残留临时文件：{leftovers:?}");
}

#[test]
fn test_safe_fs_temp_dir_is_unique_and_isolated() {
    let (_dir, fs) = real_fs("tempdir", 1024);
    let a = fs.ensure_temp_dir("job").expect("建临时目录");
    let b = fs.ensure_temp_dir("job").expect("再建一个");
    assert_ne!(a, b);
    assert!(a.is_dir() && b.is_dir());
    assert!(
        fs.ensure_temp_dir("../escape").is_err(),
        "前缀必须过单段校验"
    );
}

#[test]
fn test_safe_fs_move_to_trash() {
    let (_dir, fs) = real_fs("trash", 1024);
    let target = fs.root().join("dead.txt");
    std::fs::write(&target, b"bye").expect("写文件");
    fs.move_to_trash(&target).expect("移入废纸篓");
    assert!(!target.exists(), "原路径必须消失");
    let trashed: Vec<_> = std::fs::read_dir(_dir.path().join("trash"))
        .expect("读废纸篓")
        .flatten()
        .collect();
    assert_eq!(trashed.len(), 1);
}
