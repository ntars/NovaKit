[简体中文](README.md) | [English](README_EN.md)

# NovaKit

**Description**: `NovaKit：新电脑装好后第一批小工具，一套即可覆盖——解压、看图转格式、截图标注、批量改名、查找重复文件、格式化 JSON、计算哈希、剪贴板记录、查看启动项，全部离线、免登录、不联网。 | NovaKit: offline utilities for a new computer — unzip, images, screenshots, rename, duplicates, JSON, hash, clipboard.`

**Topics**: `clipboard` `cross-platform` `desktop-app` `developer-tools` `file-manager` `file-tools` `hash` `image-tools` `json` `local-first` `macos` `no-account` `offline` `privacy` `rust` `screenshot` `tauri` `toolkit` `windows` `zero-telemetry`

![Status](https://img.shields.io/badge/status-M7%20ALL_CARDS_DONE-blue?style=flat-square)
![Rust](https://img.shields.io/badge/rust-2024%20edition-b7410e?style=flat-square&logo=rust&logoColor=white)
![Tauri](https://img.shields.io/badge/tauri-2-24c8db?style=flat-square&logo=tauri&logoColor=white)
[![License](https://img.shields.io/badge/license-MIT-blue?style=flat-square)](./LICENSE)

A suite of offline, account-free, network-free desktop utilities: unzip, image viewing and conversion, screenshot annotation, batch renaming, duplicate finding, JSON formatting, hashing, clipboard history and startup item inspection — over thirty tools in one install.

**One-sentence positioning**: a local desktop utility suite written in Rust + Tauri 2, gathering the scattered command-line tools and small apps needed in a new computer's first week into one window.

**What it is not**: not a cloud service (no account, no sync, no telemetry); not an everything-toolbox (it does only what is listed above); not a cross-platform file manager replacement (it does batch operations, not day-to-day browsing).

| Item | Value |
|---|---|
| Version | `0.1.0` (M7 / ALL_CARDS_DONE) |
| Maintenance | Active, single maintainer |
| Default branch | `main` |
| Licence | MIT (single licence for the whole repository, not layered by directory) |

[Quick Start](#8-quick-start) · [Core Features](#4-core-characteristics) · [Layout](#11-project-layout) · [Known Issues](#15-known-issues-and-limitations) · [Roadmap](#17-roadmap) · [Licence](#19-copyright-and-licence)

---

## 1. Name and Positioning

NovaKit is the folder you open first on a new machine: unzip, view and convert images, annotate screenshots, batch rename, find duplicates, format JSON, compute hashes, scroll clipboard history, inspect startup items. Every one of these has an existing tool, but they are spread across a dozen apps, half of which carry ads, demand a login, or quietly phone home.

The judgement behind this project: these tasks share the traits "one-off, low-frequency, batch", which makes them a good fit for one offline application rather than nine separate things each with its own popup.

| Positioning dimension | Description |
|---|---|
| Category | Desktop utility suite, not a single tool |
| Technical form | Rust backend + Tauri 2 shell + React frontend; ships as a native desktop app |
| Data boundary | Entirely local. No network requests, no accounts, no telemetry, no crash reporting |
| Coverage | Thirty-odd small tools grouped as file / image / text / system |
| Target platforms | macOS and Windows (Linux unverified) |

**Explicitly out of scope**: cloud sync, accounts, a plugin marketplace, AI features, a batch scripting engine, being a file-manager replacement. Reasoning in [§15.2](#152-unimplemented-features).

---

## 2. Introduction

On a new computer you end up installing ten separate apps — each with ads, an account, or cloud sync — just to unzip a file, view an image, take a screenshot, edit a config, or prune startup items. NovaKit targets exactly that: **one offline kit that covers the high-frequency tasks of a machine's first week**, with no accounts, no cloud sync, and no telemetry.

**Core idea**: start from "what will I actually do in week one", then map those actions to 36 tools in four tiers — pure logic, system capability, external component, and process plugin. Each tier has its own implementation and acceptance method instead of growing into an all-in-one suite.

> This repository is at **M7 / ALL_CARDS_DONE**: M1–M7 cards are complete, `cargo xtask ci` is 12/12 green and 89 tests pass. `docs/STATE.json` still lists 35 openItems; unsettled capabilities and manual steps are labelled below.

**When it fits**

- You just switched machines and want an offline, sign-in-free set of file, image, and developer tools.
- You want tool data to stay on your machine, with no accounts or cloud sync.
- You want a Tauri 2 base for an extensible, auditable desktop toolbox.

**When it does not fit**

- Office-grade document editing: this project does not embed Word/Excel/PPT rendering; double-click still opens the system default app.
- "Cleaner" behavior: it does not delete system junk, change system settings, or touch the registry.
- Mobile or web versions: desktop only for now.

### Strengths and Limits

**Strengths**

| Strength | Detail | Verification |
| --- | --- | --- |
| Offline-first | No accounts, cloud sync, or telemetry | Every tool works with the network off |
| Tiered acceptance | Each tier has its own verification method | Unit test / real device / unplug component / malformed message |
| Single clear licence | MIT across the whole repository, no directory layering | See `LICENSE` and `THIRD-PARTY.md` |

**Limits**

| Limit | Scope | Workaround |
| --- | --- | --- |
| 35 openItems remain | Contract-command registration, command naming, partial image/clipboard features, real-device notes | Track `docs/STATE.json` item by item |
| Depends on external components | Archive and transcoding tools need 7z / ffmpeg | Detected at launch with install guidance |
| Not cross-platform yet | macOS first | Windows / Linux to follow |

## 3. Core Features

The 36 tools are organised in four tiers. M1–M7 cards have landed; some capabilities are still minimal implementations, with unsettled items listed in §15.

- **Files**: batch rename, duplicate finder, hash check, split/merge, disk usage, filename search, filename encoding repair, archive/unarchive, archive preview.
- **Images**: viewer, format conversion, compression, batch processing, color picker, screenshot annotation.
- **Text and developer**: plain-text editor, Markdown preview, text toolbox, JSON formatter, encoding conversion, regex tester, timestamp converter, QR code, color converter, simple API client, calculator.
- **System**: clipboard history, notes/todos, system info and startup items, process manager, media playback and transcoding.

## 4. Core Characteristics

### Offline and account-free

- **Value**: nobody should register an account just to unzip a file.
- **Implementation**: no accounts, cloud sync, or telemetry; config goes to a local `settings.json`, data to a local `novakit.db`.
- **Difference**: compared with cloud-backed suites, the network surface is zero.
- **Evidence**: the scaffold `tauri.conf.json` grants no remote permissions.

### Four-tier tool model

- **Value**: tools have different security boundaries and acceptance methods; tiers prevent one test from masking another risk.
- **Implementation**: T0 pure Rust, T1 system capability, T2 external component, T3 process plugin, each with its own failure modes and acceptance steps.
- **Difference**: plugins speak JSON-RPC 2.0 over stdio with all permissions denied by default.
- **Evidence**: tier definitions in the manual section 2.1; plugin protocol in chapter 4.

### Auditable engineering constraints

- **Value**: desktop tools most often drift on permissions and dependencies, so the constraints must be machine-checkable.
- **Implementation**: `Cargo.toml` and `package.json` pin dependencies; no GPL/AGPL/SSPL; every source file carries an SPDX identifier.
- **Difference**: licences are not layered by directory — all source, docs and contracts are MIT.
- **Evidence**: `LICENSE` and `THIRD-PARTY.md`; scanned by `check-licenses`.

## 5. Design Details and Engineering Trade-offs

### Why start from "week one"

- **Scenario**: grouping by feature tends to inflate into an all-in-one suite.
- **Approach**: list the real actions of week one first, then map them to tools.
- **Reason**: every tool has a concrete use case instead of existing to fill a grid.

### Why no embedded Office viewer

- **Scenario**: a user may want to open docx/xlsx directly.
- **Approach**: hand it to the system default app; no in-app rendering.
- **Reason**: embedded rendering is costly, hard to keep faithful, and bloats the installer and startup.

### Why plugins are denied by default

- **Scenario**: third-party extensions may read files or make network calls.
- **Approach**: manifest declares permissions, everything denied by default, explicit grant at install time.
- **Reason**: the trust boundary belongs to the user.

## 6. Technology Stack and Dependencies

| Category | Technology | Version | Purpose |
| --- | --- | --- | --- |
| Runtime | Rust | edition 2024 | Core logic and system capabilities |
| Desktop shell | Tauri | 2.x | Window, bundling, IPC |
| Frontend | TypeScript + React | Planned | UI, calling only through `invoke()` |
| Storage | SQLite / `settings.json` | Local | Config and local data |
| External (optional) | 7-Zip / ffmpeg | On demand | Archives and media transcoding |

Dependency details and licences: see [THIRD-PARTY.md](./THIRD-PARTY.md).

## 7. Installation and Deployment

Requirements: Rust (edition 2024 toolchain), Node.js 18+, and Tauri 2 system dependencies (Xcode Command Line Tools on macOS).

```bash
git clone https://github.com/ntars/NovaKit.git
cd NovaKit
cargo build
```

Verify:

```bash
cargo run
```

Expected output:

```text
Hello, world!
```

No installer yet; this is a scaffold. Upgrade: `git pull`. Uninstall: delete the directory.

## 8. Quick Start

Minimal runnable example (current scaffold):

```bash
cd NovaKit
cargo run
```

Expected output:

```text
Hello, world!
```

Start Tauri dev mode (frontend dependencies required):

```bash
npm install
npm run tauri dev
```

## 9. Configuration

The planned configuration source is a local `settings.json`; there are no keys at scaffold stage.

| Key | Type | Default | Required | Range | Purpose | Example |
| --- | --- | --- | --- | --- | --- | --- |
| `theme` | string | `system` | No | `system` / `light` / `dark` | UI theme | `dark` |
| `language` | string | `zh-CN` | No | `zh-CN` / `en-US` | UI language | `zh-CN` |
| `tools.external.ffmpeg` | string | auto-detect | No | executable path | ffmpeg path | `/usr/local/bin/ffmpeg` |

Precedence: `settings.json` over built-in defaults. Hot reload: some UI keys apply immediately; the rest need a restart.

## 10. API and Module Reference

At scaffold stage only a placeholder Tauri command exists; there is no stable API.

```rust
#[tauri::command]
fn ping() -> String
```

Parameters: none. Returns: a fixed string. Error codes: none yet.

Example call:

```ts
import { invoke } from '@tauri-apps/api/core';
const pong = await invoke<string>('ping');
```

Rate limits: none.

## 11. Project Layout

```text
NovaKit/
├── Cargo.toml           # Rust workspace definition
├── package.json         # Frontend scripts and dependencies
├── index.html           # Frontend entry
├── vite.config.js       # Frontend build config
├── src/                 # Frontend (JSX)
├── crates/              # Tool implementations: file / image / text / media / clipboard / plugin
├── src-tauri/           # Tauri config, permission declarations and desktop command layer
├── xtask/               # Build helper tasks
└── BASELINE.md          # Development environment and gate baseline
```

## 12. Performance

No measurements at scaffold stage. Design goals (not measured):

| Metric | Goal | Note |
| --- | --- | --- |
| Cold start | Under 3 s | Tools load on demand, not all upfront |
| Installer size | Under 100 MB per platform | External components (7z/ffmpeg) shipped on demand |

## 13. Security and Privacy

Data collection: none; config and local data stay on the machine.

Transport: no network requests by default; external component calls never build shell strings.

Permission model: plugin manifests declare capabilities, denied by default, granted explicitly at install.

Known risk: loading third-party plugins carries their own risk; install only from trusted sources.

Reporting: <ntars@qq.com>.

## 14. Compatibility

| Dimension | Supported | Verified |
| --- | --- | --- |
| OS | macOS (first); Windows / Linux planned | macOS scaffold builds |
| Runtime | Rust edition 2024 | Yes |
| Desktop shell | Tauri 2 | Yes |
| Database | Local SQLite | Planned |

Not supported: mobile, web, 32-bit systems.

## 15. Known Issues and Limitations

**Known issues**

| Issue | Scope | Workaround | Tracker |
| --- | --- | --- | --- |
| Scaffold only, no usable tools | All features | Wait for the roadmap | See the roadmap below |

**Current limitations**: business code not started; frontend dependencies not wired; no installer.

**Unimplemented**

| Feature | Reason | Status |
| --- | --- | --- |
| 36 tools | Scaffold stage | Scheduled for v0.1 |
| Process plugin protocol | Waiting for core stability | Defined only in 0.1, not open |
| Auto-update | Not in a release flow yet | Scheduled |

## 16. Changelog

Versioning follows Semantic Versioning and Keep a Changelog. `0.1.0` is the scaffold version; there is no `CHANGELOG.md` yet.

## 17. Roadmap

> The following are plans, not delivery commitments; the actual scope follows release records.

| Item | Status | Target |
| --- | --- | --- |
| Core tools (files, images, text) | Planned | 0.1.0 |
| System tools (clipboard, screenshot, processes) | Planned | 0.1.0 |
| External component detection and calls | Planned | 0.1.0 |
| Process plugin protocol | After core stabilizes | TBD |

## 18. Contributing

- Setup: install the Rust 2024 toolchain, Node.js 18+, and Tauri 2 dependencies.
- Branching: feature branches off `main`.
- Commits: Conventional Commits with a descriptive subject.
- PRs: one change per PR, `cargo build` and `cargo test` green.
- Conduct: no GPL/AGPL/SSPL dependencies; new source files must carry an SPDX identifier.

## 19. Copyright and Licence

Copyright © 2026 Ntarstudio. Licensed under the MIT License.

The whole repository is under **MIT**, with no directory layering and no second licence: source (Rust / TypeScript / scripts), docs, contracts and the plugin protocol all fall under it. Full text in [LICENSE](./LICENSE).

MIT grants rights to code only, not to trademarks or assets: the "NovaKit" name, icon and UI design remain all rights reserved; the bundled ffmpeg and 7-Zip stay under their own LGPL-2.1-or-later, with full texts in `licenses/`. Itemised disclosure in [THIRD-PARTY.md](./THIRD-PARTY.md).

---

## 20. Third-Party Components and Trademarks

### 20.1 Third-party components

| Component | Licence | Notes |
|---|---|---|
| Tauri 2 | MIT / Apache-2.0 | Desktop shell and IPC |
| Rust standard library and Cargo toolchain | MIT / Apache-2.0 | Compiler and build |
| React | MIT | Frontend |
| External executables such as 7-Zip and ffmpeg | Their own licences | **Not distributed by this project**; installed by the user |

### 20.2 Redistribution requirements

Redistributing binaries or source requires keeping `LICENSE` (full MIT text) and `THIRD-PARTY.md`, and retaining the third-party licence texts shipped under `licenses/`. New dependencies must be reflected in `THIRD-PARTY.md`.

### 20.3 Trademarks

The "NovaKit" name and icon are not licensed with the code: MIT grants rights to code only, trademarks and visual assets remain all rights reserved.

The full statement is in [THIRD-PARTY.md](./THIRD-PARTY.md). **This chapter does not replace that file.**

---

## Related Files

- Changelog: [`CHANGELOG.md`](./CHANGELOG.md)
- Release process and versioning rules: [`RELEASE.md`](./RELEASE.md)
- Baseline snapshot: [`BASELINE.md`](./BASELINE.md) · [`docs/BASELINE.md`](./docs/BASELINE.md)
- Evidence log (reproducible proof for each feature): [`docs/EVIDENCE.md`](./docs/EVIDENCE.md)
- Run log: [`docs/RUNLOG.md`](./docs/RUNLOG.md)
- Handoff notes: [`docs/HANDOFF.md`](./docs/HANDOFF.md)
- Licence text: [`LICENSE`](./LICENSE) · Third-party components and trademarks: [`THIRD-PARTY.md`](./THIRD-PARTY.md)
- Chinese version: [`README.md`](./README.md)
