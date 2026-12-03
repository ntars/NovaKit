// SPDX-License-Identifier: Apache-2.0

//! `cargo xtask check-ipc`：契约 ↔ Rust ↔ TS 三向对账（手册 9.3 三条硬规则）。
//!
//! 规则 1：`ui/src/gen/ipc.ts` 与 `contracts/ipc.json` 渲染结果一致（防生成物漂移）。
//! 规则 2：每个 `#[tauri::command]` 必须在 `contracts/ipc.json` 有同名条目。
//! 规则 3：前端 `invoke('cmd_x')` 必须存在于 `contracts/ipc.json`。
//! 附加：`generate_handler!` 注册名不得超出契约；契约命令未注册时告警（`--strict` 判红，C0.10 后应为 0）。

use anyhow::{Context, Result, bail};
use regex::Regex;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::gen_ts;

#[derive(Debug, Default)]
pub struct Report {
    pub contract_commands: usize,
    pub rust_commands: usize,
    pub registered: usize,
    pub ui_invokes: usize,
    pub unregistered: usize,
}

pub fn run(root: &Path, strict_registration: bool) -> Result<Report> {
    let entries = gen_ts::load(root)?;
    let contract: BTreeSet<String> = entries.iter().map(|e| e.name.clone()).collect();

    step_generated(root, &contract)?;
    let rust_commands = step_rust(root, &contract)?;
    let registered = step_registered(root, &contract, strict_registration)?;
    let ui_invokes = step_invokes(root, &contract)?;

    Ok(Report {
        contract_commands: contract.len(),
        rust_commands,
        registered: registered.len(),
        ui_invokes,
        unregistered: contract.difference(&registered).count(),
    })
}

fn step_generated(root: &Path, contract: &BTreeSet<String>) -> Result<()> {
    println!("[check-ipc 1/4] 生成物 ↔ 契约");
    gen_ts::check(root)?;
    println!(
        "PASS: {} 与 {} 一致（{} 条命令）",
        gen_ts::OUTPUT_PATH,
        gen_ts::CONTRACT_PATH,
        contract.len()
    );
    Ok(())
}

fn step_rust(root: &Path, contract: &BTreeSet<String>) -> Result<usize> {
    println!("[check-ipc 2/4] Rust #[tauri::command] → 契约");
    let rust = rust_command_names(root)?;
    let missing: Vec<&String> = rust.difference(contract).collect();
    if !missing.is_empty() {
        bail!(
            "以下 #[tauri::command] 不在 {} 中：{}",
            gen_ts::CONTRACT_PATH,
            render_list(&missing)
        );
    }
    println!("PASS: {} 个 Rust 命令都在契约内", rust.len());
    Ok(rust.len())
}

fn step_registered(
    root: &Path,
    contract: &BTreeSet<String>,
    strict: bool,
) -> Result<BTreeSet<String>> {
    println!("[check-ipc 3/4] 契约 → generate_handler! 注册");
    let registered = registered_commands(root)?;
    let unknown: Vec<&String> = registered.difference(contract).collect();
    if !unknown.is_empty() {
        bail!(
            "generate_handler! 注册了契约外的命令：{}",
            render_list(&unknown)
        );
    }

    let unregistered: Vec<&String> = contract.difference(&registered).collect();
    if unregistered.is_empty() {
        println!("PASS: 契约 {} 条命令全部已注册", contract.len());
    } else if strict {
        bail!(
            "{} 条契约命令尚未在 generate_handler! 注册（--strict）：{}",
            unregistered.len(),
            render_list(&unregistered)
        );
    } else {
        println!(
            "WARN: {} 条契约命令尚未注册（C0.10 之前属预期；发布用 --strict 判红）",
            unregistered.len()
        );
    }
    Ok(registered)
}

fn step_invokes(root: &Path, contract: &BTreeSet<String>) -> Result<usize> {
    println!("[check-ipc 4/4] 前端 invoke → 契约");
    let invokes = ui_invoke_names(root)?;
    let bad: Vec<&String> = invokes.difference(contract).collect();
    if !bad.is_empty() {
        bail!("前端调用了契约外的命令：{}", render_list(&bad));
    }
    println!("PASS: {} 个 invoke 目标都在契约内", invokes.len());
    Ok(invokes.len())
}

fn render_list(items: &[&String]) -> String {
    const MAX: usize = 12;
    let mut joined = items
        .iter()
        .take(MAX)
        .map(|s| s.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    if items.len() > MAX {
        joined.push_str(&format!(" …（共 {} 条）", items.len()));
    }
    joined
}

fn collect_files(dir: &Path, exts: &[&str]) -> Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    collect_into(dir, exts, &mut out)?;
    out.sort();
    Ok(out)
}

fn collect_into(dir: &Path, exts: &[&str], out: &mut Vec<PathBuf>) -> Result<()> {
    if !dir.is_dir() {
        return Ok(());
    }
    let entries =
        std::fs::read_dir(dir).with_context(|| format!("读目录 {} 失败", dir.display()))?;
    for entry in entries {
        let path = entry?.path();
        if path.is_dir() {
            collect_into(&path, exts, out)?;
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| exts.contains(&e))
        {
            out.push(path);
        }
    }
    Ok(())
}

fn rust_command_names(root: &Path) -> Result<BTreeSet<String>> {
    let files = collect_files(&root.join("src-tauri/src"), &["rs"])?;
    let mut names = BTreeSet::new();
    for file in files {
        let text = std::fs::read_to_string(&file)
            .with_context(|| format!("读 {} 失败", file.display()))?;
        scan_commands(&text, &mut names);
    }
    Ok(names)
}

/// 行级扫描：`#[tauri::command]` 之后的第一个 `fn <name>`。
fn scan_commands(text: &str, names: &mut BTreeSet<String>) {
    let mut pending = false;
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with("#[tauri::command") {
            pending = true;
            continue;
        }
        if !pending || t.is_empty() || t.starts_with('#') || t.starts_with("//") {
            continue;
        }
        if let Some(name) = fn_name(t) {
            names.insert(name);
            pending = false;
        }
    }
}

fn fn_name(line: &str) -> Option<String> {
    let idx = line.find("fn ")?;
    let rest = &line[idx + 3..];
    let name: String = rest
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect();
    if name.is_empty() { None } else { Some(name) }
}

fn registered_commands(root: &Path) -> Result<BTreeSet<String>> {
    let lib = root.join("src-tauri/src/lib.rs");
    let mut out = BTreeSet::new();
    let Ok(text) = std::fs::read_to_string(&lib) else { return Ok(out); };

    // 查找 generate_handler! 所在行索引，避免注释假命中。
    let handler_idx = text.lines().position(|l| l.contains("generate_handler!") && l.contains('['));
    let handler_idx = match handler_idx { Some(i) => i, None => return Ok(out) };

    // 多行提取：从 handler 所在行开始，收集 [ 到匹配 ] 之间的字符。
    let mut depth = 0i32;
    let mut collected: Vec<char> = Vec::new();
    for (i, line) in text.lines().enumerate() {
        if i < handler_idx { continue; }
        for c in line.chars() {
            match c { '[' => depth += 1, ']' if depth > 0 => { depth -= 1; break; }, _ => { if depth > 0 { collected.push(c); } } }
        }
        if depth == 0 { break; }
    }

    let inner: String = collected.into_iter().collect();
    for token in inner.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == ':')) {
        let name = token.rsplit("::").next().unwrap_or("");
        if !name.is_empty() && name != "tauri" && name != "generate_handler" {
            out.insert(name.to_string());
        }
    }
    Ok(out)
}

fn invoke_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"invoke(?:<[^>]*>)?\(\s*["'`]([A-Za-z0-9_]+)["'`]"#)
            .expect("invoke 正则必须合法")
    })
}

fn ui_invoke_names(root: &Path) -> Result<BTreeSet<String>> {
    let files = collect_files(&root.join("ui/src"), &["ts", "tsx"])?;
    let re = invoke_regex();
    let mut names = BTreeSet::new();
    for file in files {
        let text = std::fs::read_to_string(&file)
            .with_context(|| format!("读 {} 失败", file.display()))?;
        for cap in re.captures_iter(&text) {
            if let Some(m) = cap.get(1) {
                names.insert(m.as_str().to_string());
            }
        }
    }
    Ok(names)
}
