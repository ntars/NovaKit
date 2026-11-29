// SPDX-License-Identifier: Apache-2.0

//! 配置迁移（手册 5.1）。
//!
//! 规则：每跨一版一个函数，只做「读旧键 → 写新键」，**不删未知字段**（旧版不吞新版数据）。
//! 每个迁移函数都必须有过测试的固定输入样例，见 `tests/settings_test.rs`。

use crate::error::NkError;
use serde_json::{Map, Value};

use super::SCHEMA_VERSION;

pub type MigrationFn = fn(&mut Value) -> Result<(), NkError>;

/// 一步迁移：把 `from` 版升到 `from + 1` 版。
pub struct Migration {
    pub from: u32,
    pub apply: MigrationFn,
}

/// 迁移表。新增版本时在此追加，并同步 `contracts/settings.schema.json`。
#[must_use]
pub fn migrations() -> &'static [Migration] {
    &[Migration {
        from: 0,
        apply: v0_to_v1,
    }]
}

/// 就地迁移到 `SCHEMA_VERSION`，返回最终版本号。版本高于本程序时返回 4002，且不改动输入。
pub fn migrate(value: &mut Value) -> Result<u32, NkError> {
    let mut version = value
        .get("schemaVersion")
        .and_then(Value::as_u64)
        .map_or(0, |v| u32::try_from(v).unwrap_or(u32::MAX));

    if version > SCHEMA_VERSION {
        return Err(NkError::new(4002).with_message(format!(
            "配置版本 v{version} 高于本程序支持的 v{SCHEMA_VERSION}"
        )));
    }

    while version < SCHEMA_VERSION {
        let step = migrations()
            .iter()
            .find(|m| m.from == version)
            .ok_or_else(|| {
                NkError::new(4002)
                    .with_message(format!("缺少 v{version} → v{} 的迁移", version + 1))
            })?;
        (step.apply)(value)?;
        version += 1;
        let object = value
            .as_object_mut()
            .ok_or_else(|| NkError::new(4002).with_message("配置根必须是 JSON 对象"))?;
        object.insert("schemaVersion".to_string(), Value::from(version));
    }
    Ok(version)
}

/// v0（扁平）→ v1（分层）：
/// - 顶层 `maxFileSizeMB` → `limits.maxOpenFileMB`
/// - 顶层 `clipboardHistory` → `privacy.clipboardHistory`
///
/// 未识别的键原样留在根上，交给 `AppSettings::extra` 承接。
fn v0_to_v1(value: &mut Value) -> Result<(), NkError> {
    let object = value
        .as_object_mut()
        .ok_or_else(|| NkError::new(4002).with_message("配置根必须是 JSON 对象"))?;

    if let Some(raw) = object.remove("maxFileSizeMB") {
        let mb = raw.as_u64().map_or(200, |v| v.clamp(1, 4096));
        let limits = object
            .entry("limits")
            .or_insert_with(|| Value::Object(Map::new()));
        if let Some(limits) = limits.as_object_mut() {
            limits.insert("maxOpenFileMB".to_string(), Value::from(mb));
        }
    }

    if let Some(raw) = object.remove("clipboardHistory") {
        let enabled = raw.as_bool().unwrap_or(false);
        let privacy = object
            .entry("privacy")
            .or_insert_with(|| Value::Object(Map::new()));
        if let Some(privacy) = privacy.as_object_mut() {
            privacy.insert("clipboardHistory".to_string(), Value::from(enabled));
        }
    }

    Ok(())
}
