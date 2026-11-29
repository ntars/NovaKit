// SPDX-License-Identifier: Apache-2.0

//! `check-docs`：手册 9.5 的 13 个数字守卫。
//!
//! 仓库没有入库手册副本，所以只有 4 个数字能机器求证：工具数、错误码、退出码、许可文件。
//! 其余 9 个登记在 `docs/DOC-COUNTS.json`，改手册时必须同步改它——否则这里会红。

use super::{GateReport, display};
use anyhow::{Result, bail};
use std::path::Path;

const DOC_COUNTS: &str = "docs/DOC-COUNTS.json";
const LICENSE_FILES: &[&str] = &["LICENSE", "LICENSE-MIT", "NOTICE", "LICENSING.md"];

pub fn check(root: &Path) -> Result<GateReport> {
    let path = root.join(DOC_COUNTS);
    if !path.is_file() {
        bail!("缺少 {DOC_COUNTS}：13 个数字没有登记处");
    }
    let value: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path)?)?;
    let Some(counts) = value.get("counts").and_then(|v| v.as_object()) else {
        bail!("{DOC_COUNTS} 缺少 counts 对象");
    };

    let expected_keys = [
        "tools",
        "cards",
        "autoCards",
        "manualCards",
        "errors",
        "exitCodes",
        "externalComponents",
        "tables",
        "gates",
        "deliveryChecks",
        "lifecycleStages",
        "threatCases",
        "licenseFiles",
    ];
    let mut problems = Vec::new();
    for key in expected_keys {
        if !counts.contains_key(key) {
            problems.push(format!("{DOC_COUNTS} 缺少 `{key}`"));
        }
    }

    let actual = [
        ("tools", count_array(root, "contracts/tools.json")?),
        ("errors", count_array(root, "contracts/errors.json")?),
        ("exitCodes", count_array(root, "contracts/exit-codes.json")?),
        ("licenseFiles", count_license_files(root)),
    ];

    for (key, real) in actual {
        let registered = counts.get(key).and_then(serde_json::Value::as_u64);
        if registered != Some(real as u64) {
            problems.push(format!(
                "`{key}` 登记为 {registered:?}，机器实测 {real}（改手册时两边必须一起改）"
            ));
        }
    }

    if !problems.is_empty() {
        bail!(
            "check-docs 命中 {} 处不一致：\n  {}",
            problems.len(),
            problems.join("\n  ")
        );
    }

    Ok(GateReport::new("check-docs", expected_keys.len())
        .with_note(format!("机器可证 4 项，登记 9 项（{DOC_COUNTS}）")))
}

fn count_array(root: &Path, relative: &str) -> Result<usize> {
    let path = root.join(relative);
    let value: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(&path)
            .map_err(|err| anyhow::anyhow!("读不到 {}：{err}", display(root, &path)))?,
    )?;
    value
        .as_array()
        .map(Vec::len)
        .ok_or_else(|| anyhow::anyhow!("{} 必须是数组", display(root, &path)))
}

fn count_license_files(root: &Path) -> usize {
    LICENSE_FILES
        .iter()
        .filter(|name| root.join(name).is_file())
        .count()
}
