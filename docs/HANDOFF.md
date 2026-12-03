# 交接（HANDOFF）

> 按手册 §5.7：只写「当前卡 + 下一条命令」。历史证据在 `docs/EVIDENCE.md`，机器状态在 `docs/STATE.json`。

## 当前卡

- **阶段**：M1-M7 全部 DONE
- **门禁**：`cargo xtask ci` 12/12 全绿
- **测试**：89 条测试全绿（app 26 + clipboard 21 + plugin 11 + media 31）
- **状态**：`docs/STATE.json` → `status: "ALL_CARDS_DONE"`, `nextCard: null`

## 下一条命令

```bash
cd /Users/ntars/Documents/Github/NovaKit && cargo xtask ci
```

- **成功判据**：`All CI gates passed!`（12/12）

## 未决 openItems（详见 `docs/STATE.json` §4，共 35 条）

1. 15 条契约命令尚未在 `generate_handler!` 注册（发布前补）
2. 18 条命令名不符合 `cmd_<域>_<动作>`（C1.x 统一）
3. file 域契约 params 与实现有出入（hash/rename/fixname）
4. `DOC-COUNTS.json` cards=61 与手册 v3 的 62 张不一致（待 YG 确认）
5. `cargo xtask acceptance --seal/--verify` 未实现（xtask 无 acceptance 子命令）
6. `novakit-text/src/compare.rs` 未过 SafeFs（T-M3-04 才建）
7. T-M1-03/04/T-M3-02/03 真机手记待人工点验
8. `tool/ui-selftest.ts` 未纳入 CI（手工 esbuild + node）
9. media/clipboard 业务实现仍只做入参校验（image compress/view/batch 待后续）
10. T-M1-02 两处错误码语义挤占（image 空文件→1001、plugin NotFound→1005）
11-14. 图像命令契约参数不完整（convert quality/background、compress maxSize、view resize/rotate、batch 事件频道）
15-16. sys_picker/sys_capture 部分功能需 §7 审批（NSColorSampler、字体依赖）
17-18. pdf.view 只回分页骨架，位图渲染交系统 PDF 能力（符合手册「不内嵌编辑器」）
19-20. clipboard 图片剪贴板为假实现（契约未要求）
21. app_data_dir 目录创建用 std::fs（SafeFs 无建目录接口）
22-25. 随包组件版本/参数差异（7-Zip 24.09→25.01、ffmpeg --disable-shared、x86 交叉编译缺 nasm、sidecar 只认路径不回落 PATH）
26. 视频播放交系统播放器（open），程序化控制返回 3003

## 阻塞

- 无。所有手册卡片已完成，`cargo xtask ci` 12/12 全绿。
