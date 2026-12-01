// SPDX-License-Identifier: Apache-2.0

//! `settings.json`：唯一配置源（手册 5.1）。
//!
//! 三条硬规则，全部有测试兜底：
//! 1. **原子写**：先写 `settings.json.tmp` → `sync_all` → `rename`，权限 0600。断电只会看到旧文件或新文件。
//! 2. **未知字段保留**：`#[serde(flatten)] extra`，读时忽略、写时原样带出（旧版不吃掉新版字段）。
//! 3. **损坏不静默清空**：备份成 `settings.json.bad-<ts>`，用默认值启动，由调用方提示一次。

pub mod migrate;

use crate::error::NkError;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

/// 当前配置 schema 版本。只增；读旧版必须迁移。
pub const SCHEMA_VERSION: u32 = 1;
/// 落盘文件名。
pub const FILE_NAME: &str = "settings.json";
const TMP_NAME: &str = "settings.json.tmp";

// ── 形状 ────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecentFile {
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub tool: String,
    /// ISO-8601 UTC 字符串（不引 chrono，写入方负责格式化）。
    #[serde(default)]
    pub at: String,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ComponentEntry {
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Limits {
    #[serde(rename = "maxOpenFileMB", default = "default_max_open_file_mb")]
    pub max_open_file_mb: u32,
    #[serde(rename = "clipboardItems", default = "default_clipboard_items")]
    pub clipboard_items: u32,
    #[serde(rename = "jobHistory", default = "default_job_history")]
    pub job_history: u32,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

pub(crate) fn default_max_open_file_mb() -> u32 {
    200
}

pub(crate) fn default_clipboard_items() -> u32 {
    200
}

pub(crate) fn default_job_history() -> u32 {
    100
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_open_file_mb: default_max_open_file_mb(),
            clipboard_items: default_clipboard_items(),
            job_history: default_job_history(),
            extra: Map::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Privacy {
    #[serde(rename = "clipboardHistory", default)]
    pub clipboard_history: bool,
    #[serde(rename = "fileIndexRoots", default)]
    pub file_index_roots: Vec<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Default for Privacy {
    fn default() -> Self {
        Self {
            clipboard_history: false,
            file_index_roots: Vec::new(),
            extra: Map::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LocalStats {
    #[serde(default)]
    pub launches: u64,
    #[serde(rename = "toolOpens", default)]
    pub tool_opens: BTreeMap<String, u64>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Default for LocalStats {
    fn default() -> Self {
        Self {
            launches: 0,
            tool_opens: BTreeMap::new(),
            extra: Map::new(),
        }
    }
}

/// 主窗口几何（T-M1-03）：上次关闭时的尺寸/位置/最大化状态。
///
/// 存在 `settings.json` 的 `window` 键下；缺省为 `null` → 用 `tauri.conf.json` 的默认值。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WindowGeom {
    #[serde(default)]
    pub width: u32,
    #[serde(default)]
    pub height: u32,
    #[serde(default)]
    pub x: i32,
    #[serde(default)]
    pub y: i32,
    #[serde(default)]
    pub maximized: bool,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// 配置根。字段与手册 5.1 的 JSON 一一对应；`extra` 收留本版不认识的键。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppSettings {
    #[serde(rename = "schemaVersion", default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default = "default_accent")]
    pub accent: String,
    #[serde(default = "default_locale")]
    pub locale: String,
    #[serde(rename = "lastTool", default)]
    pub last_tool: Option<String>,
    #[serde(default)]
    pub favorites: Vec<String>,
    #[serde(rename = "recentFiles", default)]
    pub recent_files: Vec<RecentFile>,
    #[serde(default)]
    pub components: BTreeMap<String, ComponentEntry>,
    #[serde(default)]
    pub limits: Limits,
    #[serde(default)]
    pub privacy: Privacy,
    #[serde(rename = "localStats", default)]
    pub local_stats: LocalStats,
    /// 主窗口几何；`null` 表示「从未调整过」，启动时沿用 tauri.conf.json。
    #[serde(default)]
    pub window: Option<WindowGeom>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

fn default_schema_version() -> u32 {
    SCHEMA_VERSION
}

fn default_theme() -> String {
    "system".to_string()
}

fn default_accent() -> String {
    "#4C8DFF".to_string()
}

fn default_locale() -> String {
    "zh-CN".to_string()
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            schema_version: default_schema_version(),
            theme: default_theme(),
            accent: default_accent(),
            locale: default_locale(),
            last_tool: None,
            favorites: Vec::new(),
            recent_files: Vec::new(),
            components: BTreeMap::new(),
            limits: Limits::default(),
            privacy: Privacy::default(),
            local_stats: LocalStats::default(),
            window: None,
            extra: Map::new(),
        }
    }
}

// ── 读 ──────────────────────────────────────────────────────────────

/// 加载结果。调用方据 `needs_notice()` 决定是否弹一次提示。
#[derive(Debug, Clone)]
pub enum LoadOutcome {
    /// 首次启动，已写出默认配置。
    Created(AppSettings),
    /// 正常读取。
    Loaded(AppSettings),
    /// 旧版本 → 已备份并迁移，已写回新版。
    Migrated {
        settings: AppSettings,
        from: u32,
        backup: PathBuf,
    },
    /// 文件损坏 → 已备份、已写回默认值、用默认值启动。
    Repaired {
        settings: AppSettings,
        backup: PathBuf,
        reason: String,
    },
}

impl LoadOutcome {
    #[must_use]
    pub fn settings(&self) -> &AppSettings {
        match self {
            Self::Created(s) | Self::Loaded(s) => s,
            Self::Migrated { settings, .. } | Self::Repaired { settings, .. } => settings,
        }
    }

    /// 需要向用户提示一次的文案；`None` 表示无需打扰。
    #[must_use]
    pub fn needs_notice(&self) -> Option<String> {
        match self {
            Self::Created(_) | Self::Loaded(_) => None,
            Self::Migrated { from, backup, .. } => Some(format!(
                "配置已从 v{from} 升级到 v{SCHEMA_VERSION}，旧文件备份在 {}",
                backup.display()
            )),
            Self::Repaired { backup, reason, .. } => Some(format!(
                "配置文件无法读取（{reason}），已用默认值启动；原文件备份在 {}",
                backup.display()
            )),
        }
    }
}

/// 读取配置。只有「目录不可读 / 版本高于本程序」才返回 `Err`；损坏一律降级为 `Repaired`。
pub fn load(dir: &Path) -> Result<LoadOutcome, NkError> {
    let path = dir.join(FILE_NAME);
    if !path.exists() {
        let settings = AppSettings::default();
        save(dir, &settings)?;
        return Ok(LoadOutcome::Created(settings));
    }

    let raw = std::fs::read_to_string(&path).map_err(|e| io_err(&path, &e))?;
    if raw.trim().is_empty() {
        return repair(dir, &path, "文件为空");
    }

    let mut value: Value = match serde_json::from_str(&raw) {
        Ok(v) => v,
        Err(e) => return repair(dir, &path, &format!("JSON 解析失败：{e}")),
    };

    let from = value
        .get("schemaVersion")
        .and_then(Value::as_u64)
        .map_or(0, |v| u32::try_from(v).unwrap_or(u32::MAX));
    if from > SCHEMA_VERSION {
        return Err(NkError::new(4002).with_message(format!(
            "配置版本 v{from} 高于本程序支持的 v{SCHEMA_VERSION}：请升级程序，或先恢复备份"
        )));
    }

    let migrated = if from < SCHEMA_VERSION {
        let backup = backup_to(&path, &format!("settings.json.bak-{}", stamp()))?;
        migrate::migrate(&mut value)?;
        Some((from, backup))
    } else {
        None
    };

    let settings: AppSettings = serde_json::from_value(value)
        .map_err(|e| NkError::new(4002).with_message(format!("配置形状不符：{e}")))?;

    if let Some((from, backup)) = migrated {
        save(dir, &settings)?;
        return Ok(LoadOutcome::Migrated {
            settings,
            from,
            backup,
        });
    }
    Ok(LoadOutcome::Loaded(settings))
}

fn repair(dir: &Path, path: &Path, reason: &str) -> Result<LoadOutcome, NkError> {
    let backup = backup_to(path, &format!("settings.json.bad-{}", stamp()))?;
    let settings = AppSettings::default();
    save(dir, &settings)?;
    Ok(LoadOutcome::Repaired {
        settings,
        backup,
        reason: reason.to_string(),
    })
}

// ── 写 ──────────────────────────────────────────────────────────────

/// 原子写：`tmp` → `fsync` → `rename`，unix 下权限 0600。
pub fn save(dir: &Path, settings: &AppSettings) -> Result<(), NkError> {
    std::fs::create_dir_all(dir).map_err(|e| io_err(dir, &e))?;
    let target = dir.join(FILE_NAME);
    let tmp = dir.join(TMP_NAME);
    let body = serde_json::to_vec_pretty(settings)
        .map_err(|e| NkError::new(4001).with_message(format!("序列化设置失败：{e}")))?;

    {
        let mut file = std::fs::File::create(&tmp).map_err(|e| io_err(&tmp, &e))?;
        file.write_all(&body).map_err(|e| io_err(&tmp, &e))?;
        file.sync_all().map_err(|e| io_err(&tmp, &e))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600))
                .map_err(|e| io_err(&tmp, &e))?;
        }
    }
    std::fs::rename(&tmp, &target).map_err(|e| io_err(&target, &e))?;
    Ok(())
}

fn backup_to(path: &Path, name: &str) -> Result<PathBuf, NkError> {
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    let backup = dir.join(name);
    std::fs::rename(path, &backup).map_err(|e| io_err(&backup, &e))?;
    Ok(backup)
}

fn stamp() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis())
}

fn io_err(path: &Path, err: &std::io::Error) -> NkError {
    NkError::new(4001).with_message(format!("读写 {} 失败：{err}", path.display()))
}

// ── 内存 + 落盘的组合 ───────────────────────────────────────────────

/// 手册附录 D 的基线 trait：读快照、以闭包改字段。
pub trait SettingsStore: Send + Sync {
    fn get(&self) -> AppSettings;
    fn patch(&self, f: &mut dyn FnMut(&mut AppSettings)) -> Result<(), NkError>;
}

/// 进程内唯一实例：内存一份，`patch` 成功后落盘；落盘失败则内存不变。
pub struct FileSettingsStore {
    dir: PathBuf,
    current: Mutex<AppSettings>,
}

impl FileSettingsStore {
    pub fn open(dir: PathBuf) -> Result<(Self, LoadOutcome), NkError> {
        let outcome = load(&dir)?;
        let current = Mutex::new(outcome.settings().clone());
        Ok((Self { dir, current }, outcome))
    }

    #[must_use]
    pub fn dir(&self) -> &Path {
        &self.dir
    }
}

impl SettingsStore for FileSettingsStore {
    fn get(&self) -> AppSettings {
        match self.current.lock() {
            Ok(guard) => guard.clone(),
            // 锁中毒：中毒者不该让设置永久不可读，取内部值继续。
            Err(poisoned) => poisoned.into_inner().clone(),
        }
    }

    fn patch(&self, f: &mut dyn FnMut(&mut AppSettings)) -> Result<(), NkError> {
        let mut guard = match self.current.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        let mut draft = guard.clone();
        f(&mut draft);
        draft.schema_version = SCHEMA_VERSION;
        save(&self.dir, &draft)?;
        *guard = draft;
        Ok(())
    }
}
