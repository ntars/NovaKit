# NovaKit 证据台账

> 口径见手册 9.4。**E1** = 命令 + 退出码 + 关键输出行；**E2** = 计数 / JSON 报告 / 产物清单；
> **E3** = 真机手记（权限弹窗、观感、首次安装）。「我试了」不算证据，E3 不能替代 E1。
> 一行一卡，按时间追加；负向证据（门禁真的会红）与正向同等重要。

| 卡 | 时间 | 级别 | 命令 | 退出码 | 关键输出 |
|---|---|---|---|---|---|
| C0.1 | 2026-11-29T13:05Z | E1 | `cargo tauri --version` · `pkg-config --version` · `node -v` | 0 | tauri-cli 2.12.6 · pkg-config 3.0.11 · node v26.13.1 |
| C0.2 | 2026-11-29T13:12Z | E2 | `ls contracts/` + 各 `Cargo.toml` 的 `version.workspace` | 0 | tools.json 36 条 · errors.json 25 条 · exit-codes.json 4 条 · ipc.json 52 条；6 个 crate + workspace 版本统一（提交 4b96a78） |
| C0.3 | 2026-11-29T13:40Z | E1 | `cargo test -p novakit-core --test contracts_test` | 0 | `14 passed; 0 failed`；契约经 `include_str!` 嵌入并校验唯一性（提交 facf7ca） |
| C0.4 | 2026-11-29T14:01Z | E1 | `cargo xtask ci` | 0 | `4/4` 门禁：Rust 编译 · core 测试 · Tauri debug build · dist 存在（提交 c52948d） |
| C0.5 | 2026-11-29T15:10Z | E1 | `cargo xtask gen-ts` | 0 | `生成 ui/src/gen/ipc.ts（52 条命令）` |
| C0.5 | 2026-11-29T15:11Z | E1 | `npm --prefix ui run build` | 0 | `tsc --noEmit` 通过；`vite v7.3.8` · 28 modules · `../dist/assets/index-DN7rUYNA.js 223.01 kB │ gzip: 69.62 kB` |
| C0.5 | 2026-11-29T15:12Z | E1 | `cargo xtask check-ipc` | 0 | 生成物一致（52 条）· Rust 命令 0 · 已注册 0 · 未注册 52（WARN，C0.10 前属预期）· 前端 invoke 0 |
| C0.5 | 2026-11-29T15:13Z | E1（负向） | 手改 `ui/src/gen/ipc.ts` 追加 2 行后 `cargo xtask check-ipc` | 1 | `FAIL: ui/src/gen/ipc.ts 与契约不一致（生成物漂移）` + `行数不同：期望 237 行，实际 239 行` |
| C0.5 | 2026-11-29T15:14Z | E1（负向） | `src-tauri/src/bogus_probe.rs` 放一个契约外 `#[tauri::command] fn cmd_bogus_probe` 后 `cargo xtask check-ipc` | 1 | `FAIL: 以下 #[tauri::command] 不在 contracts/ipc.json 中：cmd_bogus_probe` |
| C0.5 | 2026-11-29T15:15Z | E1（负向） | `ui/src/main.tsx` 追加 `invoke("cmd_ghost_probe")` 后 `cargo xtask check-ipc` | 1 | `FAIL: 前端调用了契约外的命令：cmd_ghost_probe` |
| C0.5 | 2026-11-29T15:16Z | E1 | 上述三处探针全部还原后 `cargo xtask check-ipc` | 0 | `check-ipc 通过：契约 52 · Rust 命令 0 · 已注册 0 · 未注册 52 · 前端 invoke 0` |
| C0.5 | 2026-11-29T15:17Z | E1 | `cargo fmt --all --check` | 0 | 无差异（顺手清掉 C0.2–C0.4 遗留的 20 个文件空白差异） |
| C0.5 | 2026-11-29T15:18Z | E1 | `cargo clippy -p novakit-xtask --all-targets -- -D warnings` | 0 | `Finished dev profile`，无告警 |
| C0.5 | 2026-11-29T15:19Z | E1 | `cargo xtask ci` | 0 | `5/5` 门禁：Rust 编译 · core 测试 31 条 · Tauri debug build · check-ipc（contract=52 rust=0 registered=0 invokes=0）· dist 存在 |
| C0.6 | 2026-11-29T16:05Z | E1 | `cargo test -p novakit-core --test settings_test` | 0 | `13 passed; 0 failed`（默认值 / 首次创建 / roundtrip / 无 tmp 残留 / 0600 权限 / 未知字段保留 / 损坏+空文件降级 / v0→v1 固定样例 / 迁移备份 / 未来版本拒绝且不改写 / store patch 跨重启） |
| C0.6 | 2026-11-29T16:06Z | E1 | `cargo test -p novakit-core --test error_contract_test` | 0 | `3 passed`：25 条错误码的 name/message 与 `contracts/errors.json` 逐条一致、action ≤12 字、未知码降级为 UNKNOWN |
| C0.6 | 2026-11-29T16:07Z | E1 | `cargo clippy -p novakit-core --all-targets -- -D warnings` | 0 | `Finished dev profile`（修掉 `assertions_on_constants` 与 `field_reassign_with_default` 两处） |
| C0.6 | 2026-11-29T16:09Z | E1 | `cargo xtask ci` | 0 | `5/5` 门禁；core 测试 16+14+3+13 = 46 条全过；check-ipc 仍 `contract=52 rust=0 registered=0 invokes=0` |
| C0.6 | 2026-11-29T16:10Z | E2（负向） | `settings_test::test_corrupt_json_is_repaired_with_backup` / `test_newer_version_is_rejected_without_touching_file` | 0 | 断言：坏 JSON → `Repaired` 且 `settings.json.bad-<ms>` 内容等于原文；`schemaVersion:99` → `NkError{code:4002,name:MIGRATION_FAILED}` 且原文件字节不变 |
| C0.7 | 2026-11-29T16:20Z | E1 | `cargo test -p novakit-core --test safe_path_test` | 0 | `15 passed; 0 failed`：相对路径落根内 / `../..` 逃逸 1002 / 绝对路径（/etc/hosts）1002 / `~` 展开出根 1002 / 兄弟目录 `a` vs `ab` 组件级判定 / 软链指向根外 1002 且 message 含「符号链接」/ 读缺失 1003 / 写允许新建但要父目录 / 形态空串·NUL·换行·1025 字节各 1001 / check_segment 拒绝 `/` `\` `..` `.` 与 >255 / SafeFs 读上限 1004 / 原子写无 `.tmp` 残留 / 临时目录唯一且前缀过校验 / 移入废纸篓后原路径消失 |
| C0.7 | 2026-11-29T16:21Z | E1 | `cargo clippy -p novakit-core --all-targets -- -D warnings` | 0 | `Finished dev profile` |
| C0.7 | 2026-11-29T16:23Z | E1 | `cargo xtask ci` | 0 | `5/5` 门禁；core 测试 16+14+3+15+13 = 61 条全过 |
| C0.8 | 2026-11-29T16:35Z | E1 | `cargo test -p novakit-core --test runner_test` | 0 | `9 passed; 0 failed`（0.23s）：`echo hello world` 捕获 stdout/exit 0 · 参数 `a; echo pwned \| cat` 原样传递（不经 shell）· `ls /不存在` 退出码非 0 但仍是 `Ok` 且 stderr 非空 · `sleep 5` + 200ms 超时 → `3004 TASK_TIMEOUT` 且 <3s · `cat` 100KB + 上限 1024 → stdout 恰好 1024 字节且 `truncated=true` · 不存在的可执行文件 → `2001` · 逐行回调收到 alpha/beta/gamma · `sleep 10` + 150ms 取消 → `1007 TOOL_CANCELLED` 且 <5s |
| C0.8 | 2026-11-29T16:36Z | E1 | `cargo clippy -p novakit-core --all-targets -- -D warnings` | 0 | `Finished dev profile` |
| C0.8 | 2026-11-29T16:38Z | E1 | `cargo xtask ci` | 0 | `5/5` 门禁；core 测试 16+14+3+9+15+13 = 70 条全过 |
| C0.9 | 2026-11-29T17:05Z | E1 | `cargo xtask check-ui && cargo xtask check-size && cargo xtask check-licenses && cargo xtask check-refs && cargo xtask check-skips && cargo xtask check-docs && cargo xtask check-manifest` | 0 | 七条全 PASS：check-ui 2 项 · check-size 51 项（Rust 依赖 12 / TS 依赖 8）· check-licenses 53 项（`licenses ok`）· check-refs 36 项（26 条版本号 commit 记 NOTE）· check-skips 52 项 · check-docs 13 项 · check-manifest 9 项 |
| C0.9 | 2026-11-29T17:07Z | E1 | 负向注入 5 条（改→跑→恢复） | 全部 exit 1 | T1 `ui/src/main.tsx:31` 加 `localStorage.getItem` → `出现越权符号 localStorage`；T2 `tests/_size_probe.rs` 70 行函数 → `函数 probe_long 有 70 行，超过 60 行`；T3 `tools.json` 的 `file.rename/fd` license 改 `GPL-3.0` → `不在白名单` + `纯 GPL 系源码只允许 copied=false + why 非空`；T4 `DOC-COUNTS.json` tools 36→35 → `` `tools` 登记为 Some(35)，机器实测 36 ``；T5 删 `fs/mod.rs` 的 SPDX 头 → `check-licenses` exit 1 |
| C0.9 | 2026-11-29T17:09Z | E1 | `cargo xtask ci` | 0 | `12/12` 门禁全 PASS（check-ipc → check-ui → check-size → check-licenses → check-refs → check-skips → check-docs → check-manifest → cargo check → core tests → tauri build → dist） |
| C0.10 | 2026-11-29T17:28Z | E1 | `cargo tauri build --debug` | 0 | `Built application at: target/debug/app`；`Bundling NovaKit.app (…/bundle/macos/NovaKit.app)`；`Finished 1 bundle`，`30.25 MiB` |
| C0.10 | 2026-11-29T17:28Z | E1 | `test -d target/debug/bundle/macos/NovaKit.app` | 0 | 目录存在（`APP_BUNDLE_OK`，`du -sh` = 30M） |
| C0.10 | 2026-11-29T17:29Z | E1 | `cargo xtask check-ipc` | 0 | `契约 52 · Rust 命令 1 · 已注册 1 · 未注册 51 · 前端 invoke 1` —— ping 链路真正连通（不再是 0/0/0） |
| C0.10 | 2026-11-29T17:30Z | E1 | `cargo xtask ci` | 0 | `12/12` 全 PASS |
