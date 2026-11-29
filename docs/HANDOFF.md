# NovaKit Handoff

## 当前卡: C0.6（下一张）
## 状态: PENDING
## 下一步: 设置存储 —— `crates/novakit-core/src/settings/` + `src-tauri/src/commands/settings.rs` + 落盘与失败注入（磁盘写满 4001，旧设置不丢）

## 上一卡: C0.5 已完成（gate=green）
### 证据
- `docs/EVIDENCE.md` 中 C0.5 的 9 行 E1（含 3 条负向注入：生成物漂移 / 契约外命令 / 契约外 invoke 各自 exit 1）
- `cargo xtask ci` → 5/5，exit 0
- `npm --prefix ui run build` → exit 0，`vite v7.3.8`，产物落到仓库根 `dist/`

### 本次改动
- 新增 `crates/novakit-xtask/src/gen_ts.rs`（契约 → TS 渲染，确定性、按参数名字典序）
- 新增 `crates/novakit-xtask/src/check_ipc.rs`（4 步对账 + `--strict-registration`）
- 改写 `crates/novakit-xtask/src/main.rs`：新增 `gen-ts` / `check-ipc` 子命令；`ci` 扩到 5 门禁（`--quiet` 收敛输出）
- 新增 `ui/`（React 19 + TS + Vite 骨架）：`package.json`、`vite.config.ts`（`outDir: "../dist"`）、`tsconfig.json`、`index.html`、`src/main.tsx`
- 新增 `ui/src/gen/ipc.ts`（生成物，52 条命令；**手改会被 check-ipc 判红**）
- 删除仓库根旧脚手架：`index.html`、`package.json`、`package-lock.json`、`vite.config.js`、`src/`（含误放的 `src/main.rs`）
- `dist/` 从版本库移除（`.gitignore` 已覆盖）
- `cargo fmt --all` 清掉 C0.2–C0.4 遗留的 20 个文件空白差异
- workspace 依赖新增 `serde` / `serde_json` / `regex`；移除未使用的 `semver`（C0.9 做版本一致性检查时再加回）

### 已知约束（下一卡必须遵守）
- `@tauri-apps/api` 必须与 Rust `tauri` 同 major.minor：当前 `tauri 2.12.7` ↔ `@tauri-apps/api ~2.12.5`。升任一侧都要同步另一侧，否则 `cargo tauri build` 报 version mismatched。
- `ui/src/gen/**` 是生成物：任何手改一律 `cargo xtask gen-ts` 回退重生成。
- `check-ipc` 目前对「契约有命令但未注册」只 WARN；C0.10 引入 `ping` 后应转为 0，发布口径用 `--strict-registration`。

### 未提交内容: 见本次提交（C0.5）
### 门禁结论: ci 5/5 PASS（exit 0）· fmt clean · xtask clippy `-D warnings` 通过

### 环境备注
- tauri-cli: 2.12.6 · Rust 1.100.0
- Node: v26.13.1 / npm 11.20.0 · registry npmmirror
- npm 11 的 install-scripts 审批：`esbuild` / `fsevents` 的 postinstall 未执行但仍可 build（vite 自带 esbuild 二进制解析正常）；若换机器 build 失败，先 `npm --prefix ui install-scripts approve esbuild`

### 未决问题
- 6 个空壳 crate（novakit-text/file/image/clipboard/media/plugin）里有未使用的 `anyhow` 依赖告警，C0.9 一并清理
- 契约中 18 条命令名不符合 `cmd_<域>_<动作>`（如 `sys_picker`、`text_json`），C1.x 接真工具时再统一，改动需同步 gen-ts 产物

### 时间: 2026-11-29T15:20Z
### 交接人: group/ntars
