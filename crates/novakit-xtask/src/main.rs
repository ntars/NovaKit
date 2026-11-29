// SPDX-License-Identifier: Apache-2.0

mod check_ipc;
mod gen_ts;

use anyhow::{Result, bail};
use clap::Parser;
use std::process::Command;

#[derive(Parser)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Parser)]
enum Commands {
    /// 运行所有 CI 门禁
    Ci(CiArgs),
    /// 验证契约四件套 + 许可 + 文档完整性
    Validate(ValidateArgs),
    /// 从 contracts/ipc.json 生成 ui/src/gen/ipc.ts
    #[command(name = "gen-ts")]
    GenTs(GenTsArgs),
    /// 校验 Rust 命令 ↔ ipc.json ↔ TS 生成物 ↔ 前端 invoke
    #[command(name = "check-ipc")]
    CheckIpc(CheckIpcArgs),
}

#[derive(Parser)]
struct CiArgs {}

#[derive(Parser)]
struct ValidateArgs {}

#[derive(Parser)]
struct GenTsArgs {
    /// 只比对不写盘（等价 check-ipc 的第一条规则）
    #[arg(long)]
    check: bool,
}

#[derive(Parser)]
struct CheckIpcArgs {
    /// 契约命令未在 generate_handler! 注册时判红（发布用）
    #[arg(long)]
    strict_registration: bool,
}

fn main() {
    let cli = Cli::parse();
    let result = match cli.command {
        Commands::Ci(_) => run_ci(),
        Commands::Validate(_) => run_validate(),
        Commands::GenTs(args) => run_gen_ts(args.check),
        Commands::CheckIpc(args) => run_check_ipc(args.strict_registration),
    };
    if let Err(err) = result {
        eprintln!("FAIL: {err:#}");
        std::process::exit(1);
    }
}

fn gate(label: &str, ok: bool, detail: &str) {
    if ok {
        println!("PASS: {label}{detail}");
    } else {
        println!("FAIL: {label}{detail}");
        std::process::exit(1);
    }
}

fn run_ci() -> Result<()> {
    println!("Running CI gates...");

    println!("[1/5] Checking Rust compilation...");
    let status = Command::new("cargo")
        .args(["check", "--workspace", "--quiet"])
        .status()?;
    gate("Rust compilation", status.success(), "");

    println!("[2/5] Checking novakit-core tests...");
    let status = Command::new("cargo")
        .args(["test", "-p", "novakit-core", "--quiet"])
        .status()?;
    gate("novakit-core tests", status.success(), "");

    println!("[3/5] Checking Tauri debug build...");
    let status = Command::new("cargo")
        .args(["tauri", "build", "--debug", "--no-bundle"])
        .status()?;
    gate("Tauri debug build", status.success(), "");

    println!("[4/5] Checking IPC contract (rust ↔ ipc.json ↔ ts)...");
    let root = gen_ts::repo_root()?;
    let report = check_ipc::run(&root, false)?;
    gate(
        "IPC contract",
        true,
        &format!(
            " (contract={} rust={} registered={} invokes={})",
            report.contract_commands, report.rust_commands, report.registered, report.ui_invokes
        ),
    );

    println!("[5/5] Checking dist folder...");
    gate("dist folder", root.join("dist").is_dir(), "");

    println!("\nAll CI gates passed!");
    Ok(())
}

fn run_validate() -> Result<()> {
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

fn run_gen_ts(check_only: bool) -> Result<()> {
    let root = gen_ts::repo_root()?;
    if check_only {
        let count = gen_ts::check(&root)?;
        println!(
            "PASS: {} 与 {} 一致（{} 条命令）",
            gen_ts::OUTPUT_PATH,
            gen_ts::CONTRACT_PATH,
            count
        );
        return Ok(());
    }
    let path = gen_ts::write(&root)?;
    let shown = path
        .strip_prefix(&root)
        .unwrap_or(&path)
        .display()
        .to_string();
    let count = gen_ts::load(&root)?.len();
    println!("生成 {shown}（{count} 条命令）");
    Ok(())
}

fn run_check_ipc(strict_registration: bool) -> Result<()> {
    let root = gen_ts::repo_root()?;
    let report = check_ipc::run(&root, strict_registration)?;
    println!(
        "\ncheck-ipc 通过：契约 {} · Rust 命令 {} · 已注册 {} · 未注册 {} · 前端 invoke {}",
        report.contract_commands,
        report.rust_commands,
        report.registered,
        report.unregistered,
        report.ui_invokes
    );
    Ok(())
}
