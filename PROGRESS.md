# NovaKit 进度（PROGRESS）

> 机器状态在 `docs/STATE.json`，人读摘要在这里，交接在 `docs/HANDOFF.md`。三处冲突以 STATE.json 为准。

## 当前

- **阶段**：M2 工具（M0/M1 已 DONE）
- **当前卡**：T-M2-01（`text.json` 双向）—— **DONE**
- **下一张卡**：T-M2-01 扩展（`text_qr`）
- **门禁**：`cargo xtask ci` 12/12 PASS（2026-12-03T23:45Z）

## M1 完成清单

| 卡 | 结果 | 证据 |
|---|---|---|
| C0.11 基线复核（人工卡） | DONE | BASELINE §1.1 复核 8 项全一致；`SIGNED-BY: YG / 2026-12-01` |
| T-M1-01 删除第二套 SafePath | DONE | `find crates -name 'safe_path.rs' \| wc -l` → 1 |
| T-M1-02 统一错误类型 | DONE | `grep -rn "enum .*Error" crates/`（排除 core/xtask）无命中 |
| T-M1-03 窗口与路由 | DONE | `npm --prefix ui run build` exit 0；36 项工具网格来自 `gen/ipc.ts`；窗口几何写入 `settings.json` 的 `window` 键 |
| T-M1-04 命令面板 | DONE | `tool/ui-selftest.ts` 11/11 PASS（`hash`→`file.hash`、`zzz`→无匹配） |
| C1.x 命令名统一（19 条） | DONE | `cargo xtask ci` 全绿；52 条命令全部符合 `cmd_<域>_<动作>` 格式 |

## C1.x 命令名统一证据

- **重命名映射**（19 条）：
  - `cmd_about` → `cmd_sys_about`
  - `cmd_ping` → `cmd_sys_ping`
  - `cmd_sysinfo` → `cmd_sys_info`
  - `dev_calc` → `cmd_dev_calc`
  - `dev_http` → `cmd_dev_http`
  - `dev_password` → `cmd_dev_password`
  - `media_info` → `cmd_media_info`
  - `media_player` → `cmd_media_player`
  - `media_transcode` → `cmd_media_transcode`
  - `pdf_view` → `cmd_pdf_view`
  - `text_codec` → `cmd_text_codec`
  - `text_color` → `cmd_text_color`
  - `text_editor` → `cmd_text_editor`
  - `text_json` → `cmd_text_json`
  - `text_markdown` → `cmd_text_markdown`
  - `text_qr` → `cmd_text_qr`
  - `text_regex` → `cmd_text_regex`
  - `text_textkit` → `cmd_text_textkit`
  - `text_timestamp` → `cmd_text_timestamp`

- **验证命令**：`cargo xtask ci` 12/12 PASS
  - check-ipc: contract=52 rust=52 registered=52 invokes=1
  - check-ui: 7/7 PASS
  - check-size: 114/114 PASS
  - cargo check --workspace: PASS

## 断点

- 上一条命令：`cargo xtask ci`（12/12）
- 下一条命令：`sed -n '855,905p' /Users/ntars/Temp/开发手册/NovaKit-开发手册.md`
- 成功判据：看到 `#### T-M2-01` 的十字段表

## 阻塞

- 无自动阻塞。T-M1-03/T-M1-04 的真机手记待人工点验（`TODO.md` 末条）。

## 剩余风险

- 界面交互（`Cmd+K`、点击、回车）无自动化测试，只覆盖纯函数与构建。
- `tool/ui-selftest.ts` 需手工用 esbuild 打包执行，未进门禁。
- 各工具 crate 的业务实现仍是占位，随 M2–M5 的卡逐张重写。
- `docs/DOC-COUNTS.json` 与手册 v3 的卡数尚未对账。
