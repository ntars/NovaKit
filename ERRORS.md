# NovaKit 错误模式库（ERRORS）

> 手册 §0A.4：每次返工写入三元组「规则 ID → 根因 → 正确做法」，下一轮随入口包注入。
> 本文件只记**已经踩过的坑**，不记计划。

## 1. T-M1-02 错误码映射表（契约内，不许新增第 26 条码）

| crate | 原私有枚举 | 契约码 | 构造 helper |
|---|---|---|---|
| novakit-text | `TextError::EmptyInput` | 1001 INVALID_INPUT | `invalid_input("输入为空")` |
| novakit-text | `TextError::InvalidEncoding(e)` | 1001 INVALID_INPUT | `invalid_input(e)` |
| novakit-text | `TextError::FileNotFound(p)` | 1003 NOT_FOUND | `not_found(p)` |
| novakit-file | `FileError::PathTraversalAttempt(p)` | 1002 PATH_ESCAPE | `path_escape(p)` |
| novakit-file | `FileError::InvalidPath(m)` | 1001 INVALID_INPUT | `invalid_input(m)` |
| novakit-file | `FileError::NotFound(m)` | 1003 NOT_FOUND | `not_found(m)` |
| novakit-file | `FileError::PermissionDenied` | 2001 PERMISSION_DENIED | `permission_denied()` |
| novakit-file | `From<io::Error>` | NotFound→1003 / PermissionDenied→2001 / StorageFull→4001 / 其余→1006 | core 的 `impl From<io::Error> for NkError` |
| novakit-image | `ImageError::FileNotFound("空文件")` | 1001 INVALID_INPUT（**语义挤占**） | `invalid_input("空文件")` |
| novakit-image | `ImageError::InvalidFormat(m)` | 1001 INVALID_INPUT | `invalid_input(m)` |
| novakit-image | `ImageError::PermissionDenied` | 2001 PERMISSION_DENIED | `permission_denied()` |
| novakit-media | `MediaError::ComponentNotFound(m)` | 3001 COMPONENT_NOT_FOUND | `component_missing(m)` |
| novakit-media | `MediaError::InvalidFormat(m)` | 1001 INVALID_INPUT | `invalid_input(m)` |
| novakit-media | `MediaError::PermissionDenied` | 2001 PERMISSION_DENIED | `permission_denied()` |
| novakit-clipboard | `ClipboardError::NotAvailable` | 2003 CLIPBOARD_ACCESS_DENIED | `clipboard_denied()` |
| novakit-clipboard | `ClipboardError::PermissionDenied` | 2001 PERMISSION_DENIED | `permission_denied()` |
| novakit-clipboard | `ClipboardError::InvalidData(m)` | 1001 INVALID_INPUT | `invalid_input(m)` |
| novakit-plugin | `PluginError::NotFound(m)` | 1005 TOOL_NOT_FOUND（**语义挤占**） | `plugin_missing(m)` |
| novakit-plugin | `PluginError::InvalidProtocol(m)` | 5003 PLUGIN_COMMUNICATION_ERROR | `plugin_protocol(m)` |
| novakit-plugin | `PluginError::PermissionDenied` | 2001 PERMISSION_DENIED | `permission_denied()` |
| novakit-plugin | `PluginError::Serde(e)` | 1001 INVALID_INPUT | `serde_error(e)` |

**两处语义挤占的理由**（手册 T-M1-02 失败回退允许，登记于此以便后续卡复核）：

1. `ImageError::FileNotFound("空文件")` 原文案其实是「输入为空」，报 1003 会引导用户去找一个不存在的文件。归 1001，前端给「修改输入」。
2. `PluginError::NotFound` 指「插件没装/没注册」。25 条码里没有 PLUGIN_NOT_FOUND；最接近的 1005 TOOL_NOT_FOUND 的语义是「工具未注册」，与插件未安装同构。若 T-M6-01 引入插件装载后语义仍不准，再提新增码的裁决（R-NOVA-08 不许自造）。

## 2. 三元组

### T-M1-02 / 规则 R-NOVA-08

- **根因**：6 个工具 crate 各带一套 `XxxError` 枚举（与 core 的 `NkError` 平行），前端拿不到 `code`，无法 match 到 25 条契约码。
- **正确做法**：删除枚举，crate 只导出 `pub type Result<T> = Result<T, NkError>` + 每个语义一个 `#[must_use]` 构造 helper；`?` 走 core 的 `impl From<io::Error> for NkError`。验收靠 `grep -rn "enum .*Error" crates/`（排除 core/xtask）为空，而不是「看起来统一了」。

### T-M1-01 / 规则 R-NOVA-21

- **根因**：`crates/novakit-file/src/safe_path.rs`（98 行弱版）与 `crates/novakit-core/src/fs/safe_path.rs`（219 行七步链版）并存；弱版 `contains("..")` 会误杀 `foo..bar`、不查软链、不查 NUL。
- **正确做法**：删弱版整文件 + `lib.rs` 的 `pub mod safe_path`/`pub use` + 同文件下 4 个重复测试；能力覆盖以 core 的 `tests/safe_path_test.rs`（15 条）为准，不为「迁移测试」再抄一份。验收 `find crates -name 'safe_path.rs' | wc -l` == 1。

## 3. 环境坑

- `tauri` 不在 PATH，只有 `~/.cargo/bin/cargo-tauri`；查版本用 `cargo tauri --version`（`tauri --version` 会 `command not found`）。
- `cargo test --workspace` 之前 `anyhow`/`serde` 的 `unused_dependencies` 警告来自空壳 crate；T-M1-02 已删掉 5 处 `anyhow.workspace = true`，`serde` 的仍在（`novakit-text` 等后续卡会真用到，暂留）。
