// SPDX-License-Identifier: Apache-2.0

mod acceptance;
mod check_ipc;
mod gates;
mod gen_ts;
mod validate;

use anyhow::{Result, bail};
use clap::Parser;
use gates::GateReport;
use std::path::Path;
use std::process::Command;

#[derive(Parser)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Parser)]
enum Commands {
    /// 运行全部 12 条 CI 门禁
    Ci(CiArgs),
    /// 验证契约四件套 + 工作树干净
    Validate(ValidateArgs),
    /// 从 contracts/ipc.json 生成 ui/src/gen/ipc.ts
    #[command(name = "gen-ts")]
    GenTs(GenTsArgs),
    /// 校验 Rust 命令 ↔ ipc.json ↔ TS 生成物 ↔ 前端 invoke
    #[command(name = "check-ipc")]
    CheckIpc(CheckIpcArgs),
    /// 前端越权符号与 node: 模块
    #[command(name = "check-ui")]
    CheckUi,
    /// 文件行数、函数长度与依赖预算
    #[command(name = "check-size")]
    CheckSize,
    /// SPDX 头与目录映射、npm 禁用许可
    #[command(name = "check-licenses")]
    CheckLicenses,
    /// tools.json 的 refs 可核查性
    #[command(name = "check-refs")]
    CheckRefs,
    /// #[ignore] / it.skip 计数必须为 0
    #[command(name = "check-skips")]
    CheckSkips,
    /// 手册 9.5 的 13 个数字
    #[command(name = "check-docs")]
    CheckDocs,
    /// workspace 成员与版本三处一致
    #[command(name = "check-manifest")]
    CheckManifest,
    /// 验收命令哈希台账（§0A.6）：生成或校验 xtask/ACCEPTANCE.sha256
    #[command(name = "acceptance")]
    Acceptance(AcceptanceArgs),
}

#[derive(Parser)]
struct AcceptanceArgs {
    /// 生成/更新台账（必须人工确认）
    #[arg(long)]
    seal: bool,
    /// 校验台账（CI 与本地都跑）
    #[arg(long)]
    verify: bool,
}

#[derive(Parser)]
struct CiArgs {
    /// 任何 SKIP 都判红（发布用）
    #[arg(long)]
    strict: bool,
}

#[derive(Parser)]
struct ValidateArgs {}

#[derive(Parser)]
struct GenTsArgs {
    /// 只比对不写盘
    #[arg(long)]
    check: bool,
}

#[derive(Parser)]
struct CheckIpcArgs {
    /// 契约命令未在 generate_handler! 注册时判红（发布用）
    #[arg(long)]
    strict_registration: bool,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();
    let result = match cli.command {
        Commands::Ci(args) => run_ci(args.strict),
        Commands::Validate(_) => validate::run(),
        Commands::GenTs(args) => run_gen_ts(args.check),
        Commands::CheckIpc(args) => run_check_ipc(args.strict_registration),
        Commands::CheckUi => run_static(gates::ui::check),
        Commands::CheckSize => run_static(gates::size::check),
        Commands::CheckLicenses => run_static(gates::licenses::check),
        Commands::CheckRefs => run_static(gates::refs::check),
        Commands::CheckSkips => run_static(gates::skips::check),
        Commands::CheckDocs => run_static(gates::docs::check),
        Commands::CheckManifest => run_static(gates::manifest::check),
        Commands::Acceptance(args) => {
            match root() {
                Ok(root) => {
                    if args.seal {
                        acceptance::seal(&root)
                    } else if args.verify {
                        acceptance::verify(&root)
                    } else {
                        Err(anyhow::anyhow!("必须指定 --seal 或 --verify"))
                    }
                }
                Err(e) => Err(anyhow::anyhow!("获取仓库根目录失败: {e}")),
            }
        },
    };
    if let Err(err) = result {
        eprintln!("FAIL: {err:#}");
        std::process::exit(1);
    }
    Ok(())
}

fn root() -> Result<std::path::PathBuf> {
    gen_ts::repo_root()
}

fn gate(label: &str, ok: bool, detail: &str) {
    if ok {
        println!("PASS: {label}{detail}");
    } else {
        println!("FAIL: {label}{detail}");
        std::process::exit(1);
    }
}

fn run_static(check: fn(&Path) -> Result<GateReport>) -> Result<()> {
    let report = check(&root()?)?;
    for note in &report.notes {
        println!("NOTE: {note}");
    }
    println!("PASS: {}（检查 {} 项）", report.gate, report.checked);
    Ok(())
}

fn ci_static(check: fn(&Path) -> Result<GateReport>, strict: bool) -> Result<()> {
    let report = check(&root()?)?;
    for note in &report.notes {
        println!("NOTE: {note}");
    }
    if strict && report.skipped() {
        bail!("{} 在 --strict 下有 SKIP", report.gate);
    }
    println!("PASS: {}（检查 {} 项）", report.gate, report.checked);
    Ok(())
}

fn run_ci(strict: bool) -> Result<()> {
    println!("Running CI gates...");
    let root = root()?;

    println!("[1/12] check-ipc ...");
    let report = check_ipc::run(&root, strict)?;
    println!(
        "PASS: check-ipc (contract={} rust={} registered={} invokes={})",
        report.contract_commands, report.rust_commands, report.registered, report.ui_invokes
    );

    println!("[2/12] check-ui ...");
    ci_static(gates::ui::check, strict)?;

    println!("[3/12] check-size ...");
    ci_static(gates::size::check, strict)?;

    println!("[4/12] check-licenses ...");
    ci_static(gates::licenses::check, strict)?;

    println!("[5/12] check-refs ...");
    ci_static(gates::refs::check, strict)?;

    println!("[6/12] check-skips ...");
    ci_static(gates::skips::check, strict)?;

    println!("[7/12] check-docs ...");
    ci_static(gates::docs::check, strict)?;

    println!("[8/12] check-manifest ...");
    ci_static(gates::manifest::check, strict)?;

    println!("[9/12] cargo check --workspace ...");
    let status = Command::new("cargo")
        .args(["check", "--workspace", "--quiet"])
        .status()?;
    gate("Rust compilation", status.success(), "");

    println!("[10/12] cargo test -p novakit-core ...");
    let status = Command::new("cargo")
        .args(["test", "-p", "novakit-core", "--quiet"])
        .status()?;
    gate("novakit-core tests", status.success(), "");

    println!("[11/12] cargo tauri build --debug --no-bundle ...");
    let status = Command::new("cargo")
        .args(["tauri", "build", "--debug", "--no-bundle"])
        .status()?;
    gate("Tauri debug build", status.success(), "");

    println!("[12/12] dist folder ...");
    gate("dist folder", root.join("dist").is_dir(), "");

    println!("\nAll CI gates passed!");
    Ok(())
}

fn run_gen_ts(check_only: bool) -> Result<()> {
    let root = root()?;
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
    let root = root()?;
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
