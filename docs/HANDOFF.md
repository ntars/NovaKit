# NovaKit Handoff

## 当前卡: C0.11（人工卡，停等人）
## 状态: BLOCKED-ON-HUMAN
## 下一步: 复核 `docs/BASELINE.md` 并把 `SIGNED-BY:` 填上真实姓名；验收 `grep -q "rustc 1.100" docs/BASELINE.md && grep -q SIGNED-BY docs/BASELINE.md`

## 上一卡: C0.10 已完成（gate=green）
### 证据
- `docs/EVIDENCE.md` 中 C0.10 的 4 行（tauri build / test -d / check-ipc 1-1-1 / ci 12-12）
- `cargo tauri build --debug` → `Bundling NovaKit.app` / `Finished 1 bundle` / 30.25 MiB，exit 0
- `test -d target/debug/bundle/macos/NovaKit.app` → exit 0
- `cargo xtask ci` → 12/12，exit 0

### 本次改动
- 新增 `src-tauri/src/commands/mod.rs`、`src-tauri/src/commands/ping.rs`
  - `PingResult { ok: bool, version: &'static str, uptime_ms: u64 }`（derive Serialize）
  - `#[tauri::command] pub fn cmd_ping() -> PingResult`，`START: OnceLock<Instant>` 记进程启动时刻，`env!("CARGO_PKG_VERSION")` 取版本
- `src-tauri/src/lib.rs`：加 `mod commands;` 与 `.invoke_handler(tauri::generate_handler![commands::ping::cmd_ping])`
- `src-tauri/tauri.conf.json`：`productName` `novakit` → `NovaKit`（验收路径要 `NovaKit.app`）；窗口 1280×800，`minWidth 960` / `minHeight 640` / `center: true`；`bundle.targets` `["dmg"]` → `["app"]`
- `ui/src/main.tsx`：`App` 组件 + `useEffect` 调 `invoke<PingResult>("cmd_ping")`，三态 `pending/ok/error`，`describe(bridge)` 出文案；保留 `IPC_COMMAND_COUNT` 展示

### 设计要点（下一卡要沿用）
- **命令体只做三件事**：解析参数、调 core、封装返回；业务逻辑不许写在 `src-tauri/`
- 命令名必须与 `contracts/ipc.json` 一致，`check-ipc` 第 2 条会拦
- 前端 invoke 用 `@tauri-apps/api/core` 的 `invoke`，不加 `plugin-fs`/`plugin-shell`（check-ui 会拦）
- `bundle.targets` 只留 `app`：dmg 打包与签名属发布卡，C0.10 只要求 `.app`

### 未提交内容: 见本次提交（C0.10）
### 门禁结论: ci 12/12 PASS · fmt clean · core+xtask clippy `-D warnings` 通过

### 环境备注
- tauri-cli 2.12.6 · Rust 1.100.0 · Node v26.13.1 / npm 11.20.0（npmmirror）
- `@tauri-apps/api ~2.12.5` 与 Rust `tauri 2.12.7` 必须同 minor

### 未决问题
- 51 条契约命令尚未注册（C1.x–C6.x 逐卡补齐；`check-ipc --strict-registration` 在发布时判红）
- 空壳 crate 仍有 unused dependency 警告（text/file/image/clipboard/media/plugin），随 M1+ 实现自然消失
- 18 条命令名不符合 `cmd_<域>_<动作>`，C1.x 统一

### 时间: 2026-11-29T17:31Z
### 交接人: group/ntars
