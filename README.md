[简体中文](README.md) | [English](README_EN.md)

# NovaKit

**仓库描述**：`NovaKit：新电脑装好后第一批小工具，一套即可覆盖——解压、看图转格式、截图标注、批量改名、查找重复文件、格式化 JSON、计算哈希、剪贴板记录、查看启动项，全部离线、免登录、不联网。 | NovaKit: offline utilities for a new computer — unzip, images, screenshots, rename, duplicates, JSON, hash, clipboard.`

**话题标签**：`clipboard` `cross-platform` `desktop-app` `developer-tools` `file-manager` `file-tools` `hash` `image-tools` `json` `local-first` `macos` `no-account` `offline` `privacy` `rust` `screenshot` `tauri` `toolkit` `windows` `zero-telemetry`

![Status](https://img.shields.io/badge/status-M7%20ALL_CARDS_DONE-blue?style=flat-square)
![Rust](https://img.shields.io/badge/rust-2024%20edition-b7410e?style=flat-square&logo=rust&logoColor=white)
![Tauri](https://img.shields.io/badge/tauri-2-24c8db?style=flat-square&logo=tauri&logoColor=white)
[![License](https://img.shields.io/badge/license-MIT-blue?style=flat-square)](./LICENSE)

一套离线、免登录、不联网的桌面小工具合集：解压、看图转格式、截图标注、批量改名、查找重复文件、格式化 JSON、计算哈希、剪贴板记录、查看启动项，三十多个工具装一次全有。

**一句话定位**：一个 Rust + Tauri 2 写的本地桌面工具集，把新电脑装好后第一批要用的零散命令行与小软件收进一个窗口。

**不是什么**：不是云服务（无账号、无同步、无遥测）；不是全能工具箱（只做上面列举的事）；不是跨平台文件管理器替代品（只做批量操作，不做日常浏览）。

| 项 | 值 |
|---|---|
| 当前版本 | `1.0.0`（M7 / ALL_CARDS_DONE） |
| 维护状态 | 活跃开发，单人项目 |
| 默认分支 | `main` |
| 许可 | MIT（全仓单一许可，不按目录区分；商标与素材归属另见 `THIRD-PARTY.md`） |

[快速开始](#八快速开始) · [核心特性](#四核心特性) · [目录结构](#十一目录结构) · [已知问题与限制](#十五已知问题与限制) · [后续路线图](#十七后续路线图) · [许可证](#十九版权与许可)

---

## 一、项目名称与定位

NovaKit 是「新电脑装好之后第一件事」的那个文件夹：解压、看图和转格式、截图标注、批量改名、找重复文件、格式化 JSON、算哈希、翻剪贴板历史、看启动项。这些事每一件都有现成工具，但散在十几个软件里，其中一半带广告、要登录或者偷偷联网。

本项目的判断是：这批工具的共同特征是「一次性、低频、批量」，适合合并成一个离线应用，而不是装十个各有各的弹窗的东西。

| 定位维度 | 说明 |
|---|---|
| 品类 | 桌面工具集（utility suite），不是单个工具 |
| 技术形态 | Rust 后端 + Tauri 2 壳 + React 前端，产物是原生桌面应用 |
| 数据边界 | 全部本地。无网络请求、无账号、无遥测、无崩溃上报 |
| 覆盖面 | 三十余个小工具，按「文件 / 图像 / 文本 / 系统」四组归类 |
| 目标平台 | macOS 与 Windows（Linux 未验证） |

**明确不做**：云同步、账号体系、插件市场、AI 功能、批量脚本引擎、文件管理器替代品。理由见 [§15.2](#152-未实现功能)。

---

## 二、项目简介

换一台新电脑，为了「解压、看图、截图、改配置、清启动项」，常常要装十个各自带广告、带账号、带云同步的软件。NovaKit 要解决的就是这件事：**用一套离线小工具覆盖新机第一周的高频操作**，不引入账号、云同步与遥测。

**核心思路**：以「装完系统第一周会用到什么」反推工具清单，把 36 个工具分成四层——纯逻辑、系统能力、外部组件、进程插件——每一层对应不同的实现与验收方式，而不是把它们做成一个不断膨胀的「全能软件」。

> 当前仓库处于 **M7 / ALL_CARDS_DONE**：M1–M7 卡片完成，`cargo xtask ci` 12/12 全绿，89 条测试通过；Rust 17347 行、前端 TypeScript 937 行。`docs/STATE.json` 仍列 35 条 openItems，未收口项与人工环节在下文明确标注。

**适用场景**

- 刚换电脑，想要一套不联网、不注册就能用的文件、图片与开发小工具。
- 希望工具数据只留在本机，不接受账号体系与云同步。
- 想基于 Tauri 2 做一套可扩展、可审计的桌面工具箱。

**不适用场景**

- 需要 Office 级文档编辑：本项目不内嵌 Word/Excel/PPT 渲染，双击仍交给系统默认程序。
- 需要「清理大师」：本项目不删系统垃圾、不改系统设置、不写注册表。
- 需要移动端或 Web 版：当前只做桌面端。

### 优势与局限

**优势**

| 优势 | 说明 | 验证方式 |
| --- | --- | --- |
| 离线优先 | 无账号、无云同步、无遥测 | 断网后全部工具可用 |
| 分层验收 | 四层工具各有对应验证方式 | 每层单测 / 真机 / 拔组件 / 坏消息 |
| 许可单一清晰 | 全仓统一 MIT，不按目录分层 | 见 `LICENSE` 与 `THIRD-PARTY.md` |

**局限**

| 局限 | 影响范围 | 临时规避方式 |
| --- | --- | --- |
| 35 条 openItems 未收口 | 契约命令注册、命令名规范、图像/剪贴板部分能力、真机手记等 | 按 `docs/STATE.json` 逐条处理 |
| 依赖外部组件 | 压缩、转码类工具需 7z / ffmpeg | 启动时检测并给出安装指引 |
| 平台未全覆盖 | 首发聚焦 macOS | Windows / Linux 后续跟进 |

## 三、核心功能

36 个工具按四层组织，M1–M7 卡片均已落地；部分能力仍为最小实现，未收口项见 §15。

- **文件类**：批量重命名、重复文件查找、哈希校验、文件分割合并、磁盘空间分析、文件名搜索、编码修复、解压压缩、压缩包预览。
- **图片类**：图片查看、格式转换、图片压缩、批量处理、屏幕取色、截图标注。
- **文本与开发类**：纯文本编辑器、Markdown 预览、文本工具箱、JSON 格式化、编码转换、正则测试、时间戳转换、二维码、颜色转换、简易 API 调试、计算器。
- **系统类**：剪贴板历史、便签待办、系统信息与启动项、进程管理、媒体播放与转码。

## 四、核心特性

### 离线且免登录

- **价值**：工具不应该为了用一个压缩包而要求注册账号。
- **实现方式**：不引入账号、云同步与遥测；配置写入本地 `settings.json`，数据写入本地 `novakit.db`。
- **差异化**：与带云服务的全家桶相比，本项目的网络请求面为零。
- **证据**：骨架期 `tauri.conf.json` 不配置远端权限。

### 四层工具模型

- **价值**：不同工具的安全边界与验收方式不同，分层避免用同一种测试掩盖风险。
- **实现方式**：T0 纯 Rust、T1 系统能力、T2 外部组件、T3 进程插件；每层有独立的失败模式与验收动作。
- **差异化**：插件走 JSON-RPC 2.0 over stdio，默认全拒权限。
- **证据**：分层定义见手册 2.1；插件协议见第 4 章。

### 可审计的工程约束

- **价值**：桌面工具最容易在权限与依赖上失控，约束必须可机检。
- **实现方式**：`Cargo.toml` 与 `package.json` 锁定依赖；不引入 GPL/AGPL/SSPL；源文件头带 SPDX 标识。
- **差异化**：许可不按目录分层——全部源码、文档与契约统一 MIT。
- **证据**：`LICENSE`、`THIRD-PARTY.md`；由 `check-licenses` 扫描。

## 五、设计细节与工程取舍

### 为什么按「装完系统第一周」反推

- **场景**：按功能分类容易堆成全能软件，偏离「新机第一天」。
- **处理方式**：先列真实第一周会做的动作，再映射到具体工具。
- **原因**：保证每个工具都有明确使用场景，避免为凑数而做。

### 为什么不内嵌 Office 查看

- **场景**：用户可能想直接打开 docx/xlsx。
- **处理方式**：交给系统默认程序，不在应用内渲染。
- **原因**：内嵌渲染成本高、保真难，且会拖慢安装包与启动。

### 为什么插件默认全拒

- **场景**：第三方扩展可能读取文件或发起网络请求。
- **处理方式**：manifest 声明权限，默认全拒，安装时显式授权。
- **原因**：把信任边界交给用户，而不是默认放行。

## 六、技术栈与依赖清单

| 类别 | 技术或组件 | 版本约束 | 用途 |
| --- | --- | --- | --- |
| 运行时 | Rust | edition 2024 | 核心逻辑与系统能力 |
| 桌面外壳 | Tauri | 2.x | 窗口、打包与 IPC |
| 前端 | TypeScript + React | 已接入 | 界面渲染，仅经 `invoke()` 调用 |
| 存储 | SQLite / `settings.json` | 本地 | 配置与本地数据 |
| 外部组件（可选） | 7-Zip / ffmpeg | 按需 | 压缩与音视频转码 |

第三方依赖明细与许可证见 [THIRD-PARTY.md](./THIRD-PARTY.md)。

## 七、安装与部署

环境要求：Rust（edition 2024 工具链）、Node.js 18+、Tauri 2 系统依赖（macOS 需 Xcode Command Line Tools）。

```bash
git clone https://github.com/ntars/NovaKit.git
cd NovaKit
cargo build
```

验证：

```bash
cargo run
```

预期输出：

```text
Hello, world!
```

当前为 M7 工程状态，尚无正式安装包。升级：`git pull`。卸载：删除目录。

## 八、快速开始

最小验证命令：

```bash
cd NovaKit
cargo run
```

预期输出：

```text
Hello, world!
```

接入 Tauri 开发模式（前端依赖已接入）：

```bash
npm install
npm run tauri dev
```

## 九、配置说明

配置源为本地 `settings.json`；当前键名与实现口径见 `contracts/` 与 `docs/STATE.json`。

| 键名 | 类型 | 默认值 | 必填 | 取值范围 | 作用 | 示例 |
| --- | --- | --- | --- | --- | --- | --- |
| `theme` | string | `system` | 否 | `system` / `light` / `dark` | 界面主题 | `dark` |
| `language` | string | `zh-CN` | 否 | `zh-CN` / `en-US` | 界面语言 | `zh-CN` |
| `tools.external.ffmpeg` | string | 自动检测 | 否 | 可执行文件路径 | 指定 ffmpeg 路径 | `/usr/local/bin/ffmpeg` |

配置优先级：`settings.json` > 内置默认值。热更新：部分界面项即时生效，其余需重启。

## 十、API 与模块说明

Tauri 命令层已落地，但 15 条契约命令尚未注册、18 条命令名待统一，尚不承诺稳定 API（见 `docs/STATE.json`）。

```rust
#[tauri::command]
fn ping() -> String
```

参数：无。返回值：固定字符串。错误码：暂无。

调用示例：

```ts
import { invoke } from '@tauri-apps/api/core';
const pong = await invoke<string>('ping');
```

限流与配额：无。

## 十一、目录结构

```text
NovaKit/
├── Cargo.toml           # Rust 工作区定义
├── package.json         # 前端脚本与依赖
├── index.html           # 前端入口
├── vite.config.js       # 前端构建配置
├── src/                 # 前端（JSX）
├── crates/              # 工具实现：file / image / text / media / clipboard / plugin
├── src-tauri/           # Tauri 配置、权限声明与桌面端命令层
├── xtask/               # 构建辅助任务
└── BASELINE.md          # 开发环境与门禁基线
```

## 十二、性能表现

尚无完整性能实测。设计目标（非实测）：

| 指标 | 目标 | 说明 |
| --- | --- | --- |
| 冷启动 | 3 秒内 | 工具按需加载，不预载全部 |
| 安装包 | 单平台 100 MB 内 | 外部组件（7z/ffmpeg）按需分发 |

## 十三、安全与隐私

数据收集与存储：不收集用户数据；配置与本地数据仅存本机。

传输加密：默认不发起网络请求；外部组件调用不拼接 shell 字符串。

权限模型：插件 manifest 声明能力，默认全拒，安装时显式授权。

已知风险：加载第三方插件会引入其自身风险；只从可信来源安装。

漏洞上报渠道：<ntars@qq.com>。

## 十四、兼容性说明

| 维度 | 支持范围 | 验证状态 |
| --- | --- | --- |
| 操作系统 | macOS / Windows（Linux 未验证） | macOS 已验证；Windows 待目标环境 |
| 运行时 | Rust edition 2024 | 已验证 |
| 桌面外壳 | Tauri 2 | 已验证 |
| 数据库 | 本地 SQLite | 部分实现 |

明确不支持：移动端、Web 版、32 位系统。

## 十五、已知问题与限制

**已知问题**

| 问题描述 | 影响范围 | 临时规避方案 | 跟踪链接 |
| --- | --- | --- | --- |
| 15 条契约命令未注册、18 条命令名待统一等 35 项 | 发布前门禁与契约一致性 | 按 `docs/STATE.json` 处理 | 见 `docs/STATE.json` |

**当前限制**：M7 卡片完成且 CI 12/12 全绿；35 条 openItems 未收口；无正式安装包。

**未实现功能**

| 功能 | 未实现原因 | 计划状态 |
| --- | --- | --- |
| 36 个工具 | M1–M7 卡片已落地 | 部分能力仍为最小实现，见 openItems |
| 进程插件协议 | 已定义 | 待核心工具稳定后开放 |
| 自动更新 | 未进入发布流程 | 排期中 |

## 十六、更新日志

版本变更遵循语义化版本与 Keep a Changelog 结构。当前 `1.0.0` 为初始版本，对应 M7 / ALL_CARDS_DONE，尚无 `CHANGELOG.md`。

## 十七、后续路线图

> 下列内容为计划项，非交付承诺；实际范围以发布记录为准。

| 计划项 | 状态 | 目标版本 |
| --- | --- | --- |
| 核心工具落地（文件、图片、文本） | M1–M7 卡片完成 | 1.0.0 |
| 系统能力工具（剪贴板、截图、进程） | 部分实现，openItems 待收口 | 1.0.0 |
| 外部组件检测与调用 | 已接入，随包版本与参数有差异 | 1.0.0 |
| 进程插件协议 | 待核心稳定 | 未定 |

## 十八、参与贡献

- 开发环境搭建：安装 Rust 2024 工具链、Node.js 18+、Tauri 2 依赖。
- 分支模型：基于 `main` 切特性分支。
- 提交规范：Conventional Commits，中文描述改动本身。
- PR 要求：改动单一、`cargo build` 与 `cargo test` 通过。
- 行为准则：不引入 GPL/AGPL/SSPL 依赖；新增源文件须带 SPDX 标识。

## 十九、版权与许可

Copyright © 2026 星玖工作室 Ntarstudio. Licensed under the MIT License.

全仓库采用 **MIT** 许可，不按目录区分，不存在第二套许可：源码（Rust / TypeScript / 脚本）、文档、契约与插件协议统一适用，全文见 [LICENSE](./LICENSE)。

MIT 只给代码权利，不给商标权与素材权：「NovaKit」名称、图标与界面设计保留所有权利；随包分发的 ffmpeg 与 7-Zip 适用各自的 LGPL-2.1-or-later，许可全文在 `licenses/`。逐项披露见 [THIRD-PARTY.md](./THIRD-PARTY.md)。

---

## 二十、第三方组件与商标声明

### 20.1 第三方组件

| 组件 | 许可 | 说明 |
|---|---|---|
| Tauri 2 | MIT / Apache-2.0 | 桌面壳与 IPC |
| Rust 标准库与 Cargo 工具链 | MIT / Apache-2.0 | 编译器与构建 |
| React | MIT | 前端 |
| 7-Zip、ffmpeg 等外部可执行组件 | 各自许可 | **不由本项目分发**，由用户自行安装 |

### 20.2 再分发要求

再分发二进制或源码时必须保留 `LICENSE`（MIT 全文）与 `THIRD-PARTY.md`，并在分发物中保留第三方组件的许可证全文（`licenses/` 下两份须随安装包保留）。新增依赖须同步更新 `THIRD-PARTY.md`。

### 20.3 商标

「NovaKit」名称与图标不随代码授权：MIT 只给代码权利，商标与视觉资产保留所有权利。

完整声明见 [THIRD-PARTY.md](./THIRD-PARTY.md)。**本章不替代该文件。**

---

## 相关文件

- 变更记录：[`CHANGELOG.md`](./CHANGELOG.md)
- 发布流程与版本口径：[`RELEASE.md`](./RELEASE.md)
- 基线快照：[`BASELINE.md`](./BASELINE.md) · [`docs/BASELINE.md`](./docs/BASELINE.md)
- 证据登记（逐条功能对应的可复现凭据）：[`docs/EVIDENCE.md`](./docs/EVIDENCE.md)
- 运行记录：[`docs/RUNLOG.md`](./docs/RUNLOG.md)
- 交接说明：[`docs/HANDOFF.md`](./docs/HANDOFF.md)
- 许可全文：[`LICENSE`](./LICENSE) · 第三方组件与商标：[`THIRD-PARTY.md`](./THIRD-PARTY.md)
- English version: [`README_EN.md`](./README_EN.md)
