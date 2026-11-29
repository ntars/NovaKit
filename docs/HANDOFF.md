# NovaKit Handoff

## 当前卡: C0.7（下一张）
## 状态: PENDING
## 下一步: 路径闸门 —— `crates/novakit-core/src/fs/safe_path.rs` + `fs/safe_fs.rs` + `tests/safe_path_test.rs`（归一、根校验、原子写、临时目录、废纸篓）

## 上一卡: C0.6 已完成（gate=green）
### 证据
- `docs/EVIDENCE.md` 中 C0.6 的 5 行（3 条 E1 + 1 条 clippy + 1 条 E2 负向）
- `cargo test -p novakit-core --test settings_test` → 13 passed，exit 0
- `cargo test -p novakit-core --test error_contract_test` → 3 passed，exit 0
- `cargo xtask ci` → 5/5，exit 0（core 46 条测试）

### 本次改动
- 新增 `crates/novakit-core/src/error.rs`：附录 D 的 `NkError { code: u16, name: &'static str, message: String, action: String }`，`new(code)` 查静态表（25 条，镜像 `contracts/errors.json`），`with_message`、`action_for`（按 code 段推导，≤12 字）、`known_codes`
- 新增 `crates/novakit-core/src/settings/mod.rs`：`AppSettings`（schemaVersion/theme/accent/locale/lastTool/favorites/recentFiles/components/limits/privacy/localStats + `#[serde(flatten)] extra`）、`Limits`/`Privacy`/`LocalStats`/`RecentFile`/`ComponentEntry`；`load()` 返回 `LoadOutcome::{Created,Loaded,Migrated,Repaired}` 并带 `needs_notice()`；`save()` 原子写（tmp → write_all → sync_all → chmod 0600 → rename）；`SettingsStore` trait + `FileSettingsStore`（内存 Mutex + 落盘成功才更新内存）
- 新增 `crates/novakit-core/src/settings/migrate.rs`：`migrations()` 表从 0 起连续，`migrate(&mut Value) -> Result<u32, NkError>`，`v0_to_v1` 把顶层 `maxFileSizeMB` 搬进 `limits.maxOpenFileMB`、`clipboardHistory` 搬进 `privacy.clipboardHistory`，未知键原样保留
- 新增 `contracts/settings.schema.json`（JSON Schema 2020-12，`additionalProperties: true`，`schemaVersion: const 1`）
- 新增测试 `crates/novakit-core/tests/settings_test.rs`（13 条）与 `tests/error_contract_test.rs`（3 条）
- `crates/novakit-core/src/lib.rs` 导出 `error`/`settings`；删掉占位 `assert!(true)` 测试与未使用的 `anyhow` 依赖
- workspace/core 依赖新增 `thiserror = "2"`

### 设计要点（下一卡要沿用）
- **配置文件是外部输入**：`theme`/`accent`/`locale`/`limits.*`/`privacy.*`/`localStats.*`/`recentFiles[*].*` 全部字段级 `#[serde(default)]`，缺字段补默认而不是整份拒载；只有「根不是对象」「版本高于本程序」才返回 Err(4002)
- **损坏降级三件套**：备份成 `settings.json.bad-<ms>`（内容与原文逐字节相同）→ 写回默认 → `LoadOutcome::Repaired` 携带 reason，由 UI 提示一次
- **迁移前备份** `settings.json.bak-<ms>`；迁移只前不后（手册 5.4：回滚「预期失败」）
- 错误码只有 4001/4002/4003 可用（errors.json），IO 失败统一 `NkError::new(4001).with_message(具体路径+errno)`

### 未提交内容: 见本次提交（C0.6）
### 门禁结论: ci 5/5 PASS · fmt clean · core clippy `-D warnings` 通过

### 环境备注
- tauri-cli 2.12.6 · Rust 1.100.0 · Node v26.13.1 / npm 11.20.0（npmmirror）
- `@tauri-apps/api ~2.12.5` 必须与 Rust `tauri 2.12.7` 同 minor；升任一侧要同步另一侧

### 未决问题
- 6 个空壳 crate（novakit-text/file/image/clipboard/media/plugin）仍有未使用依赖告警，C0.9 清理
- 18 条命令名不符合 `cmd_<域>_<动作>`，C1.x 接真工具时统一（改动需同步 gen-ts 产物）
- `NkError::action` 按 code 段推导而非契约字段；若将来在 errors.json 加 `action`，需同步 error.rs 与测试

### 时间: 2026-11-29T16:10Z
### 交接人: group/ntars
