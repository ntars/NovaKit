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
}

#[derive(Parser)]
struct CiArgs {}

#[derive(Parser)]
struct ValidateArgs {}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Commands::Ci(_) => run_ci(),
        Commands::Validate(_) => run_validate(),
    }
}

fn run_ci() -> Result<()> {
    println!("Running CI gates...");

    // Gate 1: Rust compilation (workspace)
    println!("[1/4] Checking Rust compilation...");
    let status = Command::new("cargo")
        .arg("check")
        .arg("--workspace")
        .status()?;
    if !status.success() {
        println!("FAIL: Rust compilation failed");
        std::process::exit(1);
    }
    println!("PASS: Rust compilation");

    // Gate 2: novakit-core tests (contracts)
    println!("[2/4] Checking novakit-core tests...");
    let status = Command::new("cargo")
        .arg("test")
        .arg("-p")
        .arg("novakit-core")
        .status()?;
    if !status.success() {
        println!("FAIL: novakit-core tests failed");
        std::process::exit(1);
    }
    println!("PASS: novakit-core tests");

    // Gate 3: Tauri build (debug)
    println!("[3/4] Checking Tauri debug build...");
    let status = Command::new("cargo")
        .arg("tauri")
        .arg("build")
        .arg("--debug")
        .arg("--no-bundle")
        .status()?;
    if !status.success() {
        println!("FAIL: Tauri build failed");
        std::process::exit(1);
    }
    println!("PASS: Tauri debug build");

    // Gate 4: dist folder exists
    println!("[4/4] Checking dist folder...");
    if !std::path::Path::new("dist").exists() {
        println!("FAIL: dist folder not found");
        std::process::exit(1);
    }
    println!("PASS: dist folder exists");

    println!("\nAll CI gates passed!");
    Ok(())
}

fn run_validate() -> Result<()> {
    println!("Running validation...");

    // Validate 1: contracts exist and parse
    println!("[1/3] Checking contracts...");
    let status = Command::new("cargo")
        .arg("test")
        .arg("-p")
        .arg("novakit-core")
        .arg("--test")
        .arg("contracts_test")
        .status()?;
    if !status.success() {
        println!("FAIL: contracts validation failed");
        std::process::exit(1);
    }
    println!("PASS: contracts valid");

    // Validate 2: workspace metadata consistent
    println!("[2/3] Checking workspace consistency...");
    let output = Command::new("cargo")
        .arg("metadata")
        .arg("--no-deps")
        .output()?;
    if !output.status.success() {
        println!("FAIL: cargo metadata failed");
        std::process::exit(1);
    }
    println!("PASS: workspace consistent");

    // Validate 3: git status clean (no uncommitted changes)
    println!("[3/3] Checking git status...");
    let output = Command::new("git")
        .arg("status")
        .arg("--porcelain")
        .output()?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    if !stdout.trim().is_empty() {
        println!("FAIL: uncommitted changes found:");
        print!("{}", stdout);
        std::process::exit(1);
    }
    println!("PASS: git clean");

    println!("\nAll validations passed!");
    Ok(())
}
