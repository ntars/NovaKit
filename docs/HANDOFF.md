# NovaKit Handoff

## 当前卡: C0.8（下一张）
## 状态: PENDING
## 下一步: Runner —— `crates/novakit-core/src/proc/runner.rs` + `tests/runner_test.rs`（超时、取消、输出上限、参数数组不经 shell、进度流）

## 上一卡: C0.7 已完成（gate=green）
### 证据
- `docs/EVIDENCE.md` 中 C0.7 的 3 行（safe_path_test 15 passed / clippy / ci 5-5）
- `cargo test -p novakit-core --test safe_path_test` → 15 passed，exit 0
- `cargo xtask ci` → 5/5，exit 0（core 61 条测试）

### 本次改动
- 新增 `crates/novakit-core/src/fs/safe_path.rs`：`resolve_checked(root, user, Mode)` 实现手册 18.4 七步链；`SafePath::resolve`（只读薄包装）与 `SafePath::is_inside`；`check_segment` 单段名校验；零件函数 `check_shape`/`expand_home`/`normalize_lexical`/`deepest_existing_ancestor`/`require_exists`/`require_parent_dir`/`check_capacity`
- 新增 `crates/novakit-core/src/fs/safe_fs.rs`：附录 D 的 `SafeFs` trait + `RealFs`（三根注入：root/temp_root/trash_root + max_read_bytes）；`read_bytes` 走 Read 闸门并受双上限（入参 min 实例上限）；`write_atomic` 同目录 tmp → write_all → sync_all → rename，失败清 tmp；`ensure_temp_dir` 前缀过 `check_segment`；`move_to_trash` 先 rename，`ErrorKind::CrossesDevices` 退化为 copy_tree + remove_tree
- 新增 `crates/novakit-core/src/fs/mod.rs`，`lib.rs` 导出 `fs`
- 新增 `crates/novakit-core/tests/safe_path_test.rs`（15 条）

### 设计要点（下一卡要沿用）
- **`is_inside` 内部先做词法归一**：传未归一路径（含 `..`）也不会给出错误的安全结论；`resolve_checked` 第 4 步重复归一是幂等的
- **读写分叉**：Read 第 5 步 canonicalize 目标本身（必须存在）；Write canonicalize 的是「最深存在祖先」，父目录必须存在且是目录
- **性能纪律**：目录遍历类工具只对根走完整七步；条目用「已解析父目录 + `check_segment` 单段名」拼，禁止逐条 canonicalize（手册 2197：差 1000 倍）
- 测试用 `TempDir` 会先 `canonicalize`，否则 macOS 的 `/var → /private/var` 软链会自己踩第 5 步

### 未提交内容: 见本次提交（C0.7）
### 门禁结论: ci 5/5 PASS · fmt clean · core clippy `-D warnings` 通过

### 环境备注
- tauri-cli 2.12.6 · Rust 1.100.0 · Node v26.13.1 / npm 11.20.0（npmmirror）
- `@tauri-apps/api ~2.12.5` 与 Rust `tauri 2.12.7` 必须同 minor

### 未决问题
- SafeFs 第 7 步只查父目录可写位；磁盘余量（≥预估×1.1）与单文件 `maxOpenFileMB` 预算留给真实写入失败与 C2.x
- 6 个空壳 crate 仍有未使用依赖告警，C0.9 清理
- 18 条命令名不符合 `cmd_<域>_<动作>`，C1.x 统一

### 时间: 2026-11-29T16:24Z
### 交接人: group/ntars
