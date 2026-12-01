# NovaKit 进度（PROGRESS）

> 机器状态在 `docs/STATE.json`，人读摘要在这里，交接在 `docs/HANDOFF.md`。三处冲突以 STATE.json 为准。

## 当前

- **阶段**：M2 工具（M0/M1 已 DONE）
- **当前卡**：T-M1-04（命令面板）—— **DONE**
- **下一张卡**：T-M2-01（`text.json` 双向）
- **门禁**：`cargo xtask ci` 12/12 PASS（2026-12-01T07:20Z）

## M1 完成清单

| 卡 | 结果 | 证据 |
|---|---|---|
| C0.11 基线复核（人工卡） | DONE | BASELINE §1.1 复核 8 项全一致；`SIGNED-BY: YG / 2026-12-01` |
| T-M1-01 删除第二套 SafePath | DONE | `find crates -name 'safe_path.rs' \| wc -l` → 1 |
| T-M1-02 统一错误类型 | DONE | `grep -rn "enum .*Error" crates/`（排除 core/xtask）无命中 |
| T-M1-03 窗口与路由 | DONE | `npm --prefix ui run build` exit 0；36 项工具网格来自 `gen/ipc.ts`；窗口几何写入 `settings.json` 的 `window` 键 |
| T-M1-04 命令面板 | DONE | `tool/ui-selftest.ts` 11/11 PASS（`hash`→`file.hash`、`zzz`→无匹配） |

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
