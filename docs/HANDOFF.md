# 交接（HANDOFF）

> 按手册 §5.7：只写「当前卡 + 下一条命令」。历史证据在 `docs/EVIDENCE.md`，机器状态在 `docs/STATE.json`。

## 当前卡

- **卡号**：T-M1-04（命令面板）—— **DONE**
- **阶段**：M1 外壳 —— 四张卡（T-M1-01…04）全部 DONE，门禁 `cargo xtask ci` 12/12
- **下一张卡**：T-M2-01（`text.json` 双向：格式化 + 压缩 + 校验 + 修复）

## 下一条命令

```bash
sed -n '855,905p' /Users/ntars/Temp/开发手册/NovaKit-开发手册.md
```

- **成功判据**：看到 `#### T-M2-01` 的十字段表，含「产出路径」与「验收命令」。

## 上一卡证据（T-M1-04）

| 项 | 命令 | 结果 |
|---|---|---|
| 构建 | `npm --prefix ui run build` | exit 0 · `✓ 34 modules transformed` |
| 纯函数自测 | `esbuild … tool/ui-selftest.ts && node /tmp/ui-selftest.cjs` | 11/11 PASS |
| 门禁 | `cargo xtask ci` | 12/12 PASS |

## 未决（详见 `TODO.md`）

- 真机手记（点开三个工具、`Cmd+K` 输入 `hash`/`zzz`）需人工点验后回填 `docs/EVIDENCE.md`。
- `tool/ui-selftest.ts` 尚未接入 `cargo xtask ci`。
- `docs/DOC-COUNTS.json` 的 `cards=61` 与手册 v3 的 62 张未对账；`firstBatchDone` 字段未加。

## 阻塞

- 无。
