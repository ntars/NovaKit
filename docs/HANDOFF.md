# NovaKit Handoff

## 当前卡: C0.9（下一张）
## 状态: PENDING
## 下一步: 七条门禁 —— `crates/novakit-xtask/src/gates/{ui,size,licenses,skips,docs,manifest,refs}.rs` + `deny.toml` + `tools/licenses.json`；验收 `cargo xtask check-ui && cargo xtask check-licenses && cargo xtask check-refs && cargo xtask check-docs`

## 上一卡: C0.8 已完成（gate=green）
### 证据
- `docs/EVIDENCE.md` 中 C0.8 的 3 行（runner_test 9 passed / clippy / ci 5-5）
- `cargo test -p novakit-core --test runner_test` → 9 passed（0.23s），exit 0
- `cargo xtask ci` → 5/5，exit 0（core 70 条测试）

### 本次改动
- 新增 `crates/novakit-core/src/proc/mod.rs`、`proc/cancel.rs`、`proc/runner.rs`
- `CancellationToken`：`Arc<AtomicBool>` 的同步实现，API 与 tokio-util 同形（`new/cancel/is_cancelled`），不引 tokio
- `ProcOutput { code: i32, stdout: String, stderr: String, truncated: bool }` + `success()`；`truncated` 是附录 D 之外的扩展，来源是 18.2 的 `meta.truncated`
- `Runner` trait（附录 D 签名）+ `StdRunner`（`max_bytes` / `poll_interval` / `grace` 可调，`Default` = 4MiB / 10ms / 2s）
- `run()`：双线程 `read_capped`（超限继续 drain 丢弃）+ 主线程 `try_wait` 轮询 + 超时 `terminate`
- `run_streaming()`：`BufReader::lines` 逐行经 mpsc 回主线程调用 `on_line`，主循环同时看 cancel 与 `try_wait`
- `terminate()`：`/bin/kill -TERM` → 轮询 `grace` → `child.kill()`（SIGKILL）→ `wait()`；用直接 exec 避开 unsafe（手册 1520 禁止手写 unsafe）
- 工具函数 `args_of(&[&str]) -> Vec<String>`、`which(name) -> Option<PathBuf>`
- 新增 `crates/novakit-core/tests/runner_test.rs`（9 条）

### 设计要点（下一卡要沿用）
- **不经 shell**：`Command::new(bin).args(args)`；测试用 `a; echo pwned | cat` 一个参数证明原样传递
- **输出上限必须继续 drain**：停止读会让子进程写管道阻塞 → 卡死，比截断更糟
- **超时/取消都要走 terminate**，不是直接 kill：先给进程 2s 体面退出（ffmpeg 需要 flush）
- 非 0 退出**不转 Err**：T2 工具要读 stderr 判断原因，`ProcOutput::success()` 由调用方判

### 未提交内容: 见本次提交（C0.8）
### 门禁结论: ci 5/5 PASS · fmt clean · core clippy `-D warnings` 通过

### 环境备注
- tauri-cli 2.12.6 · Rust 1.100.0 · Node v26.13.1 / npm 11.20.0（npmmirror）
- `@tauri-apps/api ~2.12.5` 与 Rust `tauri 2.12.7` 必须同 minor

### 未决问题
- Runner 目前同步阻塞；JobQueue（C1.5/C2.x）要并发时再评估 tokio
- 6 个空壳 crate 仍有未使用依赖告警（novakit-text/file/image/clipboard/media/plugin），C0.9 一并清理
- 18 条命令名不符合 `cmd_<域>_<动作>`，C1.x 统一

### 时间: 2026-11-29T16:39Z
### 交接人: group/ntars
