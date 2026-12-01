# NovaKit 基线（BASELINE）

> 卡：C0.11 · 性质：**人工卡**（`auto=否`）
> 状态：**已签字（2026-12-01）** —— 复核记录见 §1.1，M1 已开始。
> 验收命令：`grep -q "rustc 1.100" docs/BASELINE.md && grep -q SIGNED-BY docs/BASELINE.md`

## 1. 实测版本（2026-11-29，本机）

| 项 | 实测值 | 备注 |
|---|---|---|
| 平台 | macOS 27.2.1 / arm64 | Apple Silicon |
| rustc | `rustc 1.100.0 (0ef1bc386 2026-11-09)` | `rust-toolchain.toml` 锁定 1.100 |
| cargo | `cargo 1.100.0 (3acc79c0c 2026-11-05)` | |
| tauri-cli | `tauri-cli 2.12.6` | `cargo install tauri-cli --version "^2"` |
| tauri（Rust crate） | `2.12.7` | 与 `@tauri-apps/api ~2.12.5` 同 minor |
| Node | `v26.13.1` | |
| npm | `11.20.0` | registry = npmmirror |
| cargo-deny | `0.22.2` | `check-licenses` 依赖它 |
| 调试包体积 | `NovaKit.app` 30.25 MiB | `cargo tauri build --debug` |

### 1.1 复核记录（2026-12-01，C0.11 执行时重测）

| 项 | 复核命令 | 实测 | 与上表 |
|---|---|---|---|
| rustc | `rustc --version` | `rustc 1.100.0 (0ef1bc386 2026-11-09)` | 一致 |
| cargo | `cargo --version` | `cargo 1.100.0 (3acc79c0c 2026-11-05)` | 一致 |
| 工具链锁定 | `cat rust-toolchain.toml` | `channel = "1.100.0"` + `rustfmt`/`clippy` | 一致 |
| tauri-cli | `cargo tauri --version` | `tauri-cli 2.12.6` | 一致 |
| cargo-deny | `cargo deny --version` | `cargo-deny 0.22.2` | 一致 |
| Node | `node -v` | `v26.13.1` | 一致 |
| 包体积 | `du -sh target/debug/bundle/macos/NovaKit.app` | `30M` | 一致（30.25 MiB） |
| 门禁 | `cargo xtask ci` | `12/12`，exit 0 | 一致 |

结论：BASELINE §1 的 8 项实测值在本机可复现，§2 的默认决策与 §3 冻结表无异议。

## 1.2 体积变化记录（E-12 / 准入第 16 条）

| 日期 | 版本 | `NovaKit.app` 体积 | 变化 | 原因 |
|---|---|---|---|---|
| 2026-11-29 | 0.1.0 | 30.25 MiB | 基线 | 骨架，无外部组件 |
| 2026-12-01 | 0.2.0-dev | 83 MiB（`du -sh`） | +52.75 MiB | 随包分发 ffmpeg 7.1（LGPL，两个 arch）+ 7-Zip 25.01 |

预算 120MB，余量约 37MB。组件明细：`ffmpeg-aarch64` 20.4 MiB、`ffmpeg-x86_64` 21.9 MiB、
`7z-*` 各 5.6 MiB（universal，两份内容相同）。

## 2. 默认决策（冻结到 M7，改动需新卡）

| 域 | 决策 | 理由 |
|---|---|---|
| 框架 | Tauri 2（`2.12.x`） | 手册 1.x；调用前已实测同 minor 约束 |
| 前端 | React 19 + TS 5.9 + Vite 7 | TS 7 是 Go 重写（tsgo），不在 M0 冒险 |
| 前端职责 | 只渲染；网络/存储/文件全部走 Rust | 手册 18.2 第三条；`check-ui` 强制 |
| 命令入口 | `src-tauri/src/commands/<域>.rs`，命令名 `cmd_<域>_<动作>` | `check-ipc` 强制 |
| 业务核心 | `novakit-core` 不依赖 tauri、不知道前端存在 | 可单测、可换壳 |
| 错误 | `NkError { code, name, message, action }`，code 来自 `contracts/errors.json` | 25 条，`error_contract_test` 比对 |
| 路径 | 一切读写过 `SafePath` 七步链 + `SafeFs` | 手册 18.4 |
| 子进程 | 一律过 `Runner`（超时/取消/上限/不经 shell） | 手册 688/1087 |
| 异步 | 暂不引 tokio；Runner 为同步实现，`CancellationToken` 同形 API | C0.8 决策，接 JobQueue 时再评估 |
| 许可 | 代码 Apache-2.0；contracts/docs/插件协议 MIT；`gen/` 派生物跟 contracts 走 MIT | 手册 1.5；`check-licenses` 强制 |
| 门禁 | `ci` 12 条，静态 8 条 + 构建 4 条；`--strict` 下 SKIP 判红 | 手册 9.2/9.3 |
| 打包 | 调试只出 `.app`；dmg 与签名归发布卡 | C0.10 范围控制 |

## 3. 冻结表（不可在后续卡里悄悄改）

1. **契约四件套**：`contracts/{tools,errors,exit-codes,ipc}.json` —— 改一条要同时改代码常量与正文（`check-docs` 会红）。
2. **错误码**：25 条，段位 1xxx 输入 / 2xxx 权限 / 3xxx 任务 / 4xxx 存储 / 5xxx 插件 / 6xxx 平台。
3. **退出码**：4 条，见 `contracts/exit-codes.json`。
4. **许可**：全仓统一 MIT，见上表；文件头不必重复 SPDX 声明，以根 `LICENSE` 为准。
5. **命令命名**：`cmd_<域>_<动作>`；现存 18 条不合规者（`sys_picker`/`text_json`/`dev_calc` 等）在 C1.x 统一，不新增不合规名。
6. **目录预算**：单 `.rs` ≤500 行、单函数 ≤60 行、单 `.tsx` ≤300 行；Rust 直接依赖 ≤35、TS ≤12。

## 4. 已知欠账（M0 出口时存在，已登记）

- 51 条契约命令尚未注册（C1.x–C6.x 逐卡补；发布用 `check-ipc --strict-registration` 判红）。
- 6 个空壳 crate（text/file/image/clipboard/media/plugin）仍是占位实现，带 unused dependency 警告。
- `check-docs` 的 9 个数字是登记值（仓库未入库手册副本），改手册时须同步 `docs/DOC-COUNTS.json`。
- `SafeFs` 第 7 步只查父目录可写位；磁盘余量留给真实写入失败（4001）。
- `Runner` 的 SIGTERM 用 `/bin/kill` 直接 exec（避开 `unsafe`）。

## 5. 签字

```
SIGNED-BY: YG / 2026-12-01
```

签字即表示：上表版本与决策可接受，欠账已知悉，允许进入 M1。
