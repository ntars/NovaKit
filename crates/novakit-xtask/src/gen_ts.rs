// SPDX-License-Identifier: Apache-2.0

//! `cargo xtask gen-ts`：把 `contracts/ipc.json` 与 `contracts/tools.json` 渲染成 `ui/src/gen/ipc.ts`。
//!
//! 生成物是契约的镜像（手册 18.5：`gen/` 是生成物，手改一律回退重生成）。
//! 渲染是确定性的：参数表按参数名字典序输出，diff 只反映契约变化。

use anyhow::{Context, Result, bail};
use serde::Deserialize;
use std::path::{Path, PathBuf};

pub const CONTRACT_PATH: &str = "contracts/ipc.json";
pub const TOOLS_PATH: &str = "contracts/tools.json";
pub const OUTPUT_PATH: &str = "ui/src/gen/ipc.ts";

const HEADER: &str = "\
// SPDX-License-Identifier: MIT
// 此文件由 `cargo xtask gen-ts` 从 contracts/ipc.json 与 contracts/tools.json 生成——不要手改。
// 改契约后重新生成；`cargo xtask check-ipc` 会抓生成物漂移。

/** 参数类型标记，取值与 contracts/ipc.json 的 params 一一对应 */
export type IpcParamType = \"string\" | \"number\" | \"boolean\" | \"object\" | \"array\";
";

/// 契约里的单条命令。
#[derive(Debug, Deserialize)]
pub struct IpcEntry {
    pub name: String,
    /// 参数名 → 类型标记。serde_json 默认有序 Map，输出稳定。
    pub params: serde_json::Map<String, serde_json::Value>,
    pub returns: String,
}

/// 从当前目录向上找仓库根（以 `contracts/ipc.json` 为锚）。
pub fn repo_root() -> Result<PathBuf> {
    let mut dir = std::env::current_dir().context("读取当前目录失败")?;
    loop {
        if dir.join(CONTRACT_PATH).is_file() {
            return Ok(dir);
        }
        if !dir.pop() {
            bail!("找不到 {CONTRACT_PATH}：请在仓库根运行 `cargo xtask`");
        }
    }
}

/// 解析契约，顺带校验字段形状（类型标记必须在白名单内）。
pub fn load(root: &Path) -> Result<Vec<IpcEntry>> {
    let path = root.join(CONTRACT_PATH);
    let text =
        std::fs::read_to_string(&path).with_context(|| format!("读取 {} 失败", path.display()))?;
    let entries: Vec<IpcEntry> = serde_json::from_str(&text)
        .with_context(|| format!("{CONTRACT_PATH} 不是预期的数组形状"))?;
    if entries.is_empty() {
        bail!("{CONTRACT_PATH} 为空：至少要有 1 条命令");
    }
    for entry in &entries {
        for (key, value) in &entry.params {
            param_type(value)
                .with_context(|| format!("命令 {} 的参数 {key} 类型非法", entry.name))?;
        }
        if entry.returns.trim().is_empty() {
            bail!("命令 {} 缺少 returns", entry.name);
        }
    }
    Ok(entries)
}

/// 契约里的单个工具（只取界面展示所需的最小字段）。
#[derive(Debug, Deserialize)]
pub struct ToolEntry {
    pub id: String,
    pub title: String,
    pub tier: String,
}

/// 解析工具清单，校验非空、id 唯一、tier 在 T0–T3 内。
pub fn load_tools(root: &Path) -> Result<Vec<ToolEntry>> {
    let path = root.join(TOOLS_PATH);
    let text =
        std::fs::read_to_string(&path).with_context(|| format!("读取 {} 失败", path.display()))?;
    let tools: Vec<ToolEntry> =
        serde_json::from_str(&text).with_context(|| format!("{TOOLS_PATH} 不是预期的数组形状"))?;
    if tools.is_empty() {
        bail!("{TOOLS_PATH} 为空：至少要有 1 个工具");
    }
    let mut seen = std::collections::BTreeSet::new();
    for tool in &tools {
        if tool.id.trim().is_empty() || tool.title.trim().is_empty() {
            bail!("{TOOLS_PATH} 里有空的 id 或 title");
        }
        if !matches!(tool.tier.as_str(), "T0" | "T1" | "T2" | "T3") {
            bail!(
                "工具 {} 的 tier {:?} 非法：只允许 T0–T3",
                tool.id,
                tool.tier
            );
        }
        if !seen.insert(tool.id.clone()) {
            bail!("工具 id 重复：{}", tool.id);
        }
    }
    Ok(tools)
}

fn param_type(value: &serde_json::Value) -> Result<&'static str> {
    let raw = value
        .as_str()
        .with_context(|| format!("参数类型必须是字符串，实际是 {value}"))?;
    match raw {
        "string" => Ok("string"),
        "number" => Ok("number"),
        "boolean" => Ok("boolean"),
        "object" => Ok("object"),
        "array" => Ok("array"),
        other => bail!("未知参数类型 {other:?}：只允许 string/number/boolean/object/array"),
    }
}

/// 渲染参数表。`in_type_position` 为真时输出 TS 类型（`;` 分隔、空为 `Record<string, never>`），
/// 为假时输出运行期对象字面量（`,` 分隔、空为 `{}`）。
fn render_params(entry: &IpcEntry, in_type_position: bool) -> Result<String> {
    if entry.params.is_empty() {
        return Ok(if in_type_position {
            "Record<string, never>".to_string()
        } else {
            "{}".to_string()
        });
    }
    let sep = if in_type_position { "; " } else { ", " };
    let mut parts = Vec::with_capacity(entry.params.len());
    for (key, value) in &entry.params {
        parts.push(format!("\"{key}\": \"{}\"", param_type(value)?));
    }
    Ok(format!("{{ {} }}", parts.join(sep)))
}

/// 渲染整份 TS。纯函数：同样的契约一定得到同样的字节。
pub fn render(entries: &[IpcEntry], tools: &[ToolEntry]) -> Result<String> {
    let mut out = String::with_capacity(4096 + entries.len() * 240 + tools.len() * 96);
    out.push_str(HEADER);
    out.push('\n');
    render_commands(&mut out, entries)?;
    render_tools(&mut out, tools);
    Ok(out)
}

fn render_commands(out: &mut String, entries: &[IpcEntry]) -> Result<()> {
    out.push_str(
        "/** 全部 IPC 命令名（唯一入口：#[tauri::command]） */\nexport type IpcCommandName =\n",
    );
    for entry in entries {
        out.push_str("  | \"");
        out.push_str(&entry.name);
        out.push_str("\"\n");
    }
    out.push_str(";\n\n");

    out.push_str(
        "/** 每条命令的参数表；无参数命令为 Record<string, never> */\nexport interface IpcParamsMap {\n",
    );
    for entry in entries {
        out.push_str(&format!(
            "  \"{}\": {};\n",
            entry.name,
            render_params(entry, true)?
        ));
    }
    out.push_str("}\n\n");

    out.push_str(
        "/** 每条命令的返回类型名（结构体在 Rust 侧定义，TS 具体化见 C1.5 的 app/ipc.ts） */\nexport interface IpcReturnsMap {\n",
    );
    for entry in entries {
        out.push_str(&format!("  \"{}\": \"{}\";\n", entry.name, entry.returns));
    }
    out.push_str("}\n\n");

    out.push_str(
        "export interface IpcCommandSpec {\n  readonly name: IpcCommandName;\n  readonly params: Readonly<Record<string, IpcParamType>>;\n  readonly returns: string;\n}\n\n",
    );

    out.push_str("export const IPC_COMMANDS: readonly IpcCommandSpec[] = [\n");
    for entry in entries {
        out.push_str(&format!(
            "  {{ name: \"{}\", params: {}, returns: \"{}\" }},\n",
            entry.name,
            render_params(entry, false)?,
            entry.returns
        ));
    }
    out.push_str("];\n\n");

    out.push_str(&format!(
        "export const IPC_COMMAND_COUNT = {};\n\n",
        entries.len()
    ));
    Ok(())
}

fn render_tools(out: &mut String, tools: &[ToolEntry]) {
    out.push_str(
        "/** 工具清单（从 contracts/tools.json 生成；数组顺序即界面展示顺序） */\nexport type ToolTier = \"T0\" | \"T1\" | \"T2\" | \"T3\";\n\nexport interface ToolSpec {\n  readonly id: string;\n  readonly title: string;\n  readonly tier: ToolTier;\n}\n\n",
    );
    out.push_str("export const TOOL_ENTRIES: readonly ToolSpec[] = [\n");
    for tool in tools {
        out.push_str(&format!(
            "  {{ id: \"{}\", title: \"{}\", tier: \"{}\" }},\n",
            tool.id, tool.title, tool.tier
        ));
    }
    out.push_str("];\n\n");
    out.push_str("export const TOOL_IDS: readonly string[] = TOOL_ENTRIES.map((t) => t.id);\n\n");
    out.push_str(&format!("export const TOOL_COUNT = {};\n", tools.len()));
}

/// `cargo xtask gen-ts`：写盘。
pub fn write(root: &Path) -> Result<PathBuf> {
    let entries = load(root)?;
    let tools = load_tools(root)?;
    let content = render(&entries, &tools)?;
    let path = root.join(OUTPUT_PATH);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("创建 {} 失败", parent.display()))?;
    }
    std::fs::write(&path, content).with_context(|| format!("写 {} 失败", path.display()))?;
    Ok(path)
}

fn clip(line: &str) -> String {
    const MAX: usize = 100;
    if line.chars().count() <= MAX {
        return line.to_string();
    }
    let head: String = line.chars().take(MAX).collect();
    format!("{head}…")
}

/// `cargo xtask check-ipc` 的第一条规则：生成物必须与契约渲染结果逐字节一致。
pub fn check(root: &Path) -> Result<usize> {
    let entries = load(root)?;
    let tools = load_tools(root)?;
    let expected = render(&entries, &tools)?;
    let path = root.join(OUTPUT_PATH);
    let actual = std::fs::read_to_string(&path).unwrap_or_default();
    if actual == expected {
        return Ok(entries.len());
    }

    let mut report = String::new();
    let (want_lines, got_lines) = (expected.lines().count(), actual.lines().count());
    if want_lines != got_lines {
        report.push_str(&format!(
            "  行数不同：期望 {want_lines} 行，实际 {got_lines} 行\n"
        ));
    }
    let mut shown = 0usize;
    for (idx, (want, got)) in expected.lines().zip(actual.lines()).enumerate() {
        if want == got {
            continue;
        }
        report.push_str(&format!(
            "  第 {} 行\n    期望: {}\n    实际: {}\n",
            idx + 1,
            clip(want),
            clip(got)
        ));
        shown += 1;
        if shown == 5 {
            report.push_str("  （只列前 5 处）\n");
            break;
        }
    }
    if report.is_empty() {
        report.push_str("  文件不存在或内容为空\n");
    }
    bail!(
        "{OUTPUT_PATH} 与契约不一致（生成物漂移）\n{report}提示：运行 `cargo xtask gen-ts` 重新生成，不要手改。"
    )
}
