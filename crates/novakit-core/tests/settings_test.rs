// SPDX-License-Identifier: Apache-2.0

//! C0.6 验收：`cargo test -p novakit-core --test settings_test`
//!
//! 覆盖手册 5.1 的四条规则（原子写 / 未知字段保留 / 损坏降级 / 迁移）与 5.4 的升级前备份。

use novakit_core::settings::migrate::{self, migrations};
use novakit_core::settings::{
    self, AppSettings, FILE_NAME, FileSettingsStore, LoadOutcome, SCHEMA_VERSION, SettingsStore,
    WindowGeom,
};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// 每个用例独占一个临时目录，Drop 时清理（失败只打印，不吞掉测试结论）。
struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let path = std::env::temp_dir().join(format!(
            "novakit-settings-{tag}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&path).expect("创建临时目录");
        Self(path)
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

fn find_prefixed(dir: &Path, prefix: &str) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with(prefix) {
            return Some(entry.path());
        }
    }
    None
}

#[test]
fn test_default_values_match_manual() {
    let s = AppSettings::default();
    assert_eq!(s.schema_version, SCHEMA_VERSION);
    assert_eq!(s.theme, "system");
    assert_eq!(s.accent, "#4C8DFF");
    assert_eq!(s.locale, "zh-CN");
    assert_eq!(s.last_tool, None);
    assert_eq!(s.limits.max_open_file_mb, 200);
    assert_eq!(s.limits.clipboard_items, 200);
    assert_eq!(s.limits.job_history, 100);
    assert!(!s.privacy.clipboard_history);
    assert!(s.privacy.file_index_roots.is_empty());
    assert_eq!(s.local_stats.launches, 0);
    assert!(s.extra.is_empty());
}

#[test]
fn test_first_run_creates_file() {
    let dir = TempDir::new("first-run");
    let outcome = settings::load(dir.path()).expect("首次加载应成功");
    assert!(matches!(outcome, LoadOutcome::Created(_)));
    assert!(outcome.needs_notice().is_none());
    assert!(dir.path().join(FILE_NAME).is_file());
}

#[test]
fn test_roundtrip_equality() {
    let dir = TempDir::new("roundtrip");
    let mut s = AppSettings {
        theme: "dark".to_string(),
        ..AppSettings::default()
    };
    s.favorites.push("text.json".to_string());
    s.local_stats.launches = 7;
    settings::save(dir.path(), &s).expect("保存");

    let outcome = settings::load(dir.path()).expect("加载");
    let loaded = outcome.settings();
    assert_eq!(loaded, &s);
    assert!(matches!(outcome, LoadOutcome::Loaded(_)));
}

#[test]
fn test_atomic_write_leaves_no_tmp_file() {
    let dir = TempDir::new("atomic");
    settings::save(dir.path(), &AppSettings::default()).expect("保存");
    assert!(
        !dir.path().join("settings.json.tmp").exists(),
        "tmp 必须被 rename 走"
    );
    let names: Vec<String> = std::fs::read_dir(dir.path())
        .expect("读目录")
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    assert_eq!(names, vec![FILE_NAME.to_string()]);
}

#[cfg(unix)]
#[test]
fn test_file_permissions_are_0600() {
    use std::os::unix::fs::PermissionsExt;
    let dir = TempDir::new("perm");
    settings::save(dir.path(), &AppSettings::default()).expect("保存");
    let meta = std::fs::metadata(dir.path().join(FILE_NAME)).expect("metadata");
    assert_eq!(meta.permissions().mode() & 0o777, 0o600);
}

#[test]
fn test_unknown_fields_preserved_across_write() {
    let dir = TempDir::new("unknown");
    let raw = r##"{
        "schemaVersion": 1,
        "theme": "light",
        "accent": "#4C8DFF",
        "locale": "zh-CN",
        "futureFlag": true,
        "limits": { "maxOpenFileMB": 50, "futureLimit": 7 }
    }"##;
    std::fs::write(dir.path().join(FILE_NAME), raw).expect("写初始文件");

    let outcome = settings::load(dir.path()).expect("加载");
    let s = outcome.settings();
    assert_eq!(s.theme, "light");
    assert_eq!(s.limits.max_open_file_mb, 50);
    assert_eq!(
        s.extra.get("futureFlag"),
        Some(&serde_json::Value::Bool(true))
    );
    assert_eq!(
        s.limits.extra.get("futureLimit"),
        Some(&serde_json::Value::from(7))
    );

    settings::save(dir.path(), s).expect("写回");
    let text = std::fs::read_to_string(dir.path().join(FILE_NAME)).expect("读回");
    let value: serde_json::Value = serde_json::from_str(&text).expect("合法 JSON");
    assert_eq!(value["futureFlag"], serde_json::Value::Bool(true));
    assert_eq!(value["limits"]["futureLimit"], serde_json::Value::from(7));
}

#[test]
fn test_corrupt_json_is_repaired_with_backup() {
    let dir = TempDir::new("corrupt");
    let broken = "{ \"schemaVersion\": 1, \"theme\": ";
    std::fs::write(dir.path().join(FILE_NAME), broken).expect("写坏文件");

    let outcome = settings::load(dir.path()).expect("损坏不应阻断启动");
    let LoadOutcome::Repaired { backup, reason, .. } = &outcome else {
        panic!("应走 Repaired，实际 {outcome:?}");
    };
    assert!(reason.contains("JSON"), "原因应指出解析失败：{reason}");
    assert!(backup.is_file(), "备份文件必须存在");
    assert_eq!(
        std::fs::read_to_string(backup).expect("读备份"),
        broken,
        "备份必须是原始内容，不许清空"
    );
    assert!(outcome.needs_notice().is_some(), "损坏必须提示一次");

    let after = settings::load(dir.path()).expect("修好后再加载");
    assert!(matches!(after, LoadOutcome::Loaded(_)));
    assert_eq!(after.settings().theme, "system");
}

#[test]
fn test_empty_file_is_repaired() {
    let dir = TempDir::new("empty");
    std::fs::write(dir.path().join(FILE_NAME), "   ").expect("写空文件");
    let outcome = settings::load(dir.path()).expect("空文件不应阻断启动");
    assert!(matches!(outcome, LoadOutcome::Repaired { .. }));
    assert!(find_prefixed(dir.path(), "settings.json.bad-").is_some());
}

/// 手册 5.1 要求的固定输入样例：v0 扁平格式。
fn v0_sample() -> serde_json::Value {
    serde_json::json!({
        "schemaVersion": 0,
        "theme": "dark",
        "maxFileSizeMB": 500,
        "clipboardHistory": true,
        "futureFlag": "keep-me"
    })
}

#[test]
fn test_migrate_v0_to_v1_fixed_sample() {
    let mut value = v0_sample();
    let version = migrate::migrate(&mut value).expect("v0→v1 应成功");
    assert_eq!(version, SCHEMA_VERSION);
    assert_eq!(value["schemaVersion"], SCHEMA_VERSION);
    assert_eq!(value["limits"]["maxOpenFileMB"], 500);
    assert_eq!(value["privacy"]["clipboardHistory"], true);
    assert_eq!(value["futureFlag"], "keep-me", "未知字段不许在迁移中丢失");
    assert!(
        value.get("maxFileSizeMB").is_none(),
        "旧键必须被搬走，不能留在根上"
    );
}

#[test]
fn test_migration_table_is_contiguous() {
    for (idx, step) in migrations().iter().enumerate() {
        assert_eq!(step.from, idx as u32, "迁移表必须从 0 起连续");
    }
    assert_eq!(migrations().len() as u32, SCHEMA_VERSION);
}

#[test]
fn test_load_migrates_and_backs_up() {
    let dir = TempDir::new("migrate");
    let original = serde_json::to_string_pretty(&v0_sample()).expect("序列化");
    std::fs::write(dir.path().join(FILE_NAME), &original).expect("写 v0 文件");

    let outcome = settings::load(dir.path()).expect("迁移应成功");
    let LoadOutcome::Migrated {
        settings,
        from,
        backup,
    } = &outcome
    else {
        panic!("应走 Migrated，实际 {outcome:?}");
    };
    assert_eq!(*from, 0);
    assert!(backup.is_file(), "升级前必须备份");
    assert_eq!(std::fs::read_to_string(backup).expect("读备份"), original);
    assert_eq!(settings.limits.max_open_file_mb, 500);
    assert!(settings.privacy.clipboard_history);
    assert_eq!(
        settings.extra.get("futureFlag"),
        Some(&serde_json::Value::from("keep-me"))
    );
    assert!(outcome.needs_notice().is_some());

    let text = std::fs::read_to_string(dir.path().join(FILE_NAME)).expect("读迁移后文件");
    let value: serde_json::Value = serde_json::from_str(&text).expect("合法 JSON");
    assert_eq!(value["schemaVersion"], SCHEMA_VERSION);
}

#[test]
fn test_newer_version_is_rejected_without_touching_file() {
    let dir = TempDir::new("toonew");
    let original = r#"{ "schemaVersion": 99, "theme": "dark" }"#;
    std::fs::write(dir.path().join(FILE_NAME), original).expect("写未来版本");

    let err = settings::load(dir.path()).expect_err("未来版本必须失败");
    assert_eq!(err.code, 4002);
    assert_eq!(err.name, "MIGRATION_FAILED");
    assert_eq!(
        std::fs::read_to_string(dir.path().join(FILE_NAME)).expect("读原文件"),
        original,
        "拒绝时不许改写原文件"
    );
    assert!(find_prefixed(dir.path(), "settings.json.bak-").is_none());
}

#[test]
fn test_store_patch_persists_and_survives_reopen() {
    let dir = TempDir::new("store");
    let (store, outcome) = FileSettingsStore::open(dir.path().to_path_buf()).expect("打开");
    assert!(matches!(outcome, LoadOutcome::Created(_)));

    store
        .patch(&mut |s| {
            s.theme = "dark".to_string();
            s.limits.max_open_file_mb = 64;
            s.local_stats.launches += 1;
        })
        .expect("patch 落盘");
    assert_eq!(store.get().theme, "dark");
    assert_eq!(store.get().limits.max_open_file_mb, 64);

    let (reopened, outcome2) = FileSettingsStore::open(dir.path().to_path_buf()).expect("重开");
    assert!(matches!(outcome2, LoadOutcome::Loaded(_)));
    assert_eq!(reopened.get().theme, "dark");
    assert_eq!(reopened.get().limits.max_open_file_mb, 64);
    assert_eq!(reopened.get().local_stats.launches, 1);
    assert_eq!(reopened.dir(), dir.path());
}

#[test]
fn test_window_geometry_roundtrip_and_legacy_file() {
    let dir = TempDir::new("window");
    let (store, _) = FileSettingsStore::open(dir.path().to_path_buf()).expect("打开");
    store
        .patch(&mut |s| {
            s.window = Some(WindowGeom {
                width: 1200,
                height: 800,
                x: 40,
                y: 60,
                maximized: false,
                extra: Default::default(),
            });
        })
        .expect("写入窗口几何");

    let path = dir.path().join(FILE_NAME);
    let raw = std::fs::read_to_string(&path).expect("读回 settings.json");
    assert!(raw.contains("\"window\""), "window 键应落盘：{raw}");
    assert!(raw.contains("1200"));

    let (reopened, outcome) = FileSettingsStore::open(dir.path().to_path_buf()).expect("重开");
    assert!(matches!(outcome, LoadOutcome::Loaded(_)));
    let geom = reopened.get().window.expect("窗口几何应从磁盘恢复");
    assert_eq!(
        (geom.width, geom.height, geom.x, geom.y),
        (1200, 800, 40, 60)
    );

    // 旧版文件没有 window 键：缺省 None，且不算迁移（schemaVersion 未变）
    std::fs::write(&path, "{\"schemaVersion\":1,\"theme\":\"light\"}").expect("写旧文件");
    let (legacy, outcome) = FileSettingsStore::open(dir.path().to_path_buf()).expect("读旧文件");
    assert!(legacy.get().window.is_none());
    assert!(matches!(outcome, LoadOutcome::Loaded(_)));
}
