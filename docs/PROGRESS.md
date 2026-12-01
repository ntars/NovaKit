# NovaKit 进度与交接（PROGRESS）

> 本文件是阶段状态的唯一活账本：模型换轮、上下文压缩、换人接手都以它为准。
> 手册在 `/Users/ntars/Temp/开发手册/NovaKit-开发手册.md`，仓库内不留副本。

## 1. 状态

| 阶段 | 状态 | 卡数 | 门禁 |
|---|---|---|---|
| M1 骨架 / 契约 / 门禁 | DONE | — | `cargo xtask ci` 12/12 |
| M2 文本（json/xml/codec/regex/editor/markdown） | DONE | 6/6 | 同上 |
| M3 文件（10 工具，含 rename/dupes/search/split/disk/diff/fixname/archive/hash/confirm） | DONE | 10/10 | 同上 |
| M4 图像（8 工具） | **进行中：7/8** | T-M4-01..07 DONE，T-M4-08 未开 | 同上 |
| M5 媒体 | 未开始 | — | — |
| M6 UI | 未开始 | — | — |
| M7 交付 | 未开始 | — | — |

当前卡：**T-M4-08 `sys.clipboard`**（剪贴板历史，上限 `clipboardItems`，可搜索可钉住；验收：复制 20 条 → 重启后仍在）。

最近一次全量门禁：`cargo xtask ci` → `All CI gates passed!`（check-ipc 契约 52 · Rust 24 · 注册 24 · 未注册 28；check-size 86；check-licenses 90；check-refs 36；check-skips 89；check-docs 13；check-manifest 9）。`cargo test -p novakit-image` 55 passed。

## 2. 断点（下一条命令，可直接复制）

```bash
cd /Users/ntars/Documents/Github/NovaKit && cargo xtask ci
```

随后开工 T-M4-08：新建 `crates/novakit-image/src/clipboard.rs`（历史上限 + 搜索 + 钉住 + `SafeFs` 持久化），再补 `src-tauri/src/commands/sys.rs` 的 `cmd_clipboard_history` / `cmd_clipboard_set` / `cmd_clipboard_clear` 三条命令并注册。

## 3. 阻塞（0 项）

无阻塞。两个已记录的降级项不算阻塞，见 §4 的 openItems。

## 4. 证据（指针，不复制内容）

- 逐卡证据表：`docs/EVIDENCE.md`（T-M4-01..07 每卡至少一条 E1 命令行 + 若干 E2 真机行）
- 流水：`docs/RUNLOG.md`（每卡一行 `PASS ... gate=green commit=<pending>`）
- 机器状态：`docs/STATE.json`（`phase` / `card` / `nextCard` / `gate` / `openItems`）
- 基线：`docs/BASELINE.md`；文档计数：`docs/DOC-COUNTS.json`

当前 openItems（照 `docs/STATE.json`）：

1. 28 条契约命令尚未在 `generate_handler!` 注册（M5 之后逐卡补；发布用 `check-ipc --strict` 判红）。
2. `image` 域 18 条命令名与 `cmd_<域>_<动作>` 规范不一致（`text_json` / `pdf_view` 同类问题），契约与实现口径待统一。
3. `file` 域部分命令 params 与实现有出入（契约写 `{files}`，实现需要 `rules`）。
4. `DOC-COUNTS.json` 需随新增文档同步。
5. `acceptance` 子命令缺失（手册要求的验收台账脚本）。
6. `compare.rs` 未过 `SafeFs`（仍在用 `std::fs`）。
7. 真机手记中需人工复核的两条（截图四类标注、剪贴板重启存活）。
8. `ui-selftest` 未进 CI。
9. `image/media/clipboard` 多处占位（真系统取色、真屏幕截图的 TCC 授权、PDF 页面位图渲染）。
10. 两处错误码挤占（`image` 域与文件域共用 1001/1003 语义）。
