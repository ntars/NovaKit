// SPDX-License-Identifier: Apache-2.0

//! `validate`：契约四件套、workspace 一致性与工作树干净（手册 9.3）。
//!
//! 第 3 条要求 `git status --porcelain` 为空，所以只能在提交之后跑——这是设计，不是缺陷。

use crate::gate;
use anyhow::{Result, bail};
use std::process::Command;

pub fn run() -> Result<()> {
    println!("Running validation...");

    println!("[1/3] Checking contracts...");
    let status = Command::new("cargo")
        .args([
            "test",
            "-p",
            "novakit-core",
            "--test",
            "contracts_test",
            "--quiet",
        ])
        .status()?;
    gate("contracts valid", status.success(), "");

    println!("[2/3] Checking workspace consistency...");
    let output = Command::new("cargo")
        .args(["metadata", "--no-deps"])
        .output()?;
    gate("workspace consistent", output.status.success(), "");

    println!("[3/3] Checking git status...");
    let output = Command::new("git")
        .args(["status", "--porcelain"])
        .output()?;
    let dirty = String::from_utf8_lossy(&output.stdout);
    if !dirty.trim().is_empty() {
        println!("FAIL: uncommitted changes found:");
        print!("{dirty}");
        bail!("工作树不干净：先提交，再跑 validate");
    }
    gate("git clean", true, "");

    println!("\nAll validations passed!");
    Ok(())
}
