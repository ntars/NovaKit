# AGENTS.md

本文件是给在本仓库工作的自动化代理（agent）与人类协作者的入口指引。

## 项目一句话

NovaKit —— Tauri 2 桌面应用，"装完系统只装这一套"：剪贴板、文件、图像、媒体、文本、
系统信息等 36 个工具，单一 Rust 后端 + 原生前端，零第三方 npm 运行时依赖。

## 构建 / 测试 / 门禁入口

```bash
# 全部 12 条 CI 门禁（推荐先跑这个）
cargo xtask ci

# 单条门禁
cargo xtask check-ui          # 前端越权符号与 node: 模块
cargo xtask check-size        # 文件行数、函数长度与依赖预算
cargo xtask check-licenses    # SPDX 头与 npm 禁用许可
cargo xtask check-refs        # tools.json 的 refs 可核查性
cargo xtask check-skips       # #[ignore] / it.skip 计数必须为 0
cargo xtask check-docs        # 手册 9.5 的 13 个数字
cargo xtask check-manifest    # workspace 成员与版本三处一致
cargo xtask check-ipc         # Rust 命令 ↔ ipc.json ↔ TS 生成物 ↔ 前端 invoke

# 契约四件套校验 + 工作树干净
cargo xtask validate

# 从 contracts/ipc.json 重新生成前端 TS
cargo xtask gen-ts             # 写盘
cargo xtask gen-ts --check     # 只比对不写

# 验收命令哈希台账（§0A.6）
cargo xtask acceptance --verify   # CI 与本地都跑
cargo xtask acceptance --seal     # 改门禁/契约后重新封存，须先在 xtask/ACCEPTANCE.log 登记理由

# Rust 测试
cargo test --workspace

# Tauri 构建
cargo tauri dev                # 开发
cargo tauri build              # 出包
```

## 硬性规约（违反即门禁红）

1. **前端零第三方 npm 运行时依赖**：`ui/src/**` 只用原生 ES 模块；node: 模块、
   window.__TAURI__ 之外的越权全局一律禁止（check-ui）。
2. **Rust 侧零第三方运行时依赖**（`Cargo.toml` workspace dependencies 之外）。
3. **单一 MIT 许可**：所有源文件带 `SPDX-License-Identifier: MIT` 头；
   出现 GPL / AGPL / SSPL 即红（check-licenses）。
4. **命令名规约**：`cmd_<域>_<动作>`（BASELINE §3 冻结；存量欠账在 C1.x 统一，暂不改名）。
5. **契约先行**：改 IPC 必须同步 `contracts/ipc.json` + Rust + 前端 invoke，
   并重跑 `cargo xtask gen-ts`（check-ipc 会核对四方一致）。
6. **改门禁或契约文件**必须：改前在 `xtask/ACCEPTANCE.log` 登记理由 →
   `cargo xtask acceptance --seal` 重新封存 → `--verify` 通过。

## 关键路径

| 路径 | 内容 |
|---|---|
| `contracts/*.json` | IPC / 工具 / 错误码 / 退出码 / 设置 schema 五份契约 |
| `crates/novakit-*` | 按域拆分的 Rust 工具库（text/file/image/clipboard/media/core/plugin） |
| `crates/novakit-xtask` | 门禁与代码生成的 xtask |
| `src-tauri/` | Tauri 壳与命令注册 |
| `ui/src/` | 原生前端（含 `gen/ipc.ts` 派生物，禁止手改） |
| `docs/BASELINE.md` | 门禁与交付状态的事实快照 |
| `docs/HANDOFF.md` | 交接手册 |

## 当前状态

以 `docs/STATE.json` 与 `docs/BASELINE.md` 为准，不要依赖本文件里的快照数字。
