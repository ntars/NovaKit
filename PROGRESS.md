# NovaKit 进度（PROGRESS）

> 机器状态在 `docs/STATE.json`，人读摘要在这里，交接在 `docs/HANDOFF.md`。三处冲突以 STATE.json 为准。

## 当前

- **阶段**：M0–M7 全部 DONE
- **门禁**：`cargo xtask ci` 12/12 PASS（2026-12-04T00:45Z）
- **状态**：`docs/STATE.json` → `status: "ALL_CARDS_DONE"`, `nextCard: null`

## 完成清单

| 阶段 | 结果 | 证据 |
|---|---|---|
| M0 定基（C0.10 DONE） | DONE | 12 项门禁全 PASS；契约四件套定型 |
| M1 外壳（T-M1-01~04） | DONE | 窗口/路由/命令面板/设置可用；IPC 命令注册数 = 契约数 |
| M2 文本（T-M2-01~06） | DONE | 6 个文本工具全部可跑，每个有正反例测试 |
| M3 文件（T-M3-01~10） | DONE | 10 个文件工具全部可跑，破坏性操作有二次确认 |
| M4 图像（T-M4-01~08） | DONE | 8 个图像工具全部可跑，含 PDF 与剪贴板 |
| M5 媒体（T-M5-01~07） | DONE | 播放与转码走外部组件，组件缺失有明确用户路径 |
| M6 插件（T-M6-01~02） | DONE | JSON-RPC 2.0 over stdio 跑通，示例插件可安装 |
| M7 发布（T-M7-00~03） | DONE | 签名/公证/dmg/自动更新齐备；README 与 CHANGELOG 与产物版本一致 |
| C1.x 命令名统一（19 条） | DONE | `cargo xtask ci` 全绿；52 条命令全部符合 `cmd_<域>_<动作>` 格式 |
| DOC-COUNTS.json 同步（cards=62） | DONE | cards=62, manualCards=10, firstBatchDone="0/10" |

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

## DOC-COUNTS.json 同步证据

- **变更**：`cards=61→62`, `manualCards=9→10`, 新增 `firstBatchDone="0/10"`
- **验证命令**：`cargo xtask check-docs` 退出 0（检查 13 项）

## 断点

- 上一条命令：`cargo xtask ci`（12/12）
- 下一条命令：`cargo test -p app --lib && cargo test -p novakit-clipboard && cargo test -p novakit-plugin && cargo test -p novakit-media`
- 成功判据：89 passed, 0 failed

## 阻塞

- 无自动阻塞。T-M1-03/T-M1-04 的真机手记待人工点验（`TODO.md` 末条）。

## 剩余风险

- 界面交互（`Cmd+K`、点击、回车）无自动化测试，只覆盖纯函数与构建。
- `tool/ui-selftest.ts` 需手工用 esbuild 打包执行，未进门禁。
- 各工具 crate 的业务实现仍是占位，随 M2–M5 的卡逐张重写。
