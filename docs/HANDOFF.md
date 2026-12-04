# 交接（HANDOFF）

> 按手册 §5.7：只写「当前卡 + 下一条命令」。历史证据在 `docs/EVIDENCE.md`，机器状态在 `docs/STATE.json`。

## 当前卡

- **阶段**：M0–M7 全部 DONE
- **门禁**：`cargo xtask ci` 12/12 全绿
- **测试**：89 条测试全绿（app 26 + clipboard 21 + plugin 11 + media 31）
- **状态**：`docs/STATE.json` → `status: "ALL_CARDS_DONE"`, `nextCard: null`
- **C1.x 命令名统一**：52 条命令全部符合 `cmd_<域>_<动作>` 格式（19 条重命名完成）
- **DOC-COUNTS.json 同步**：cards=62, manualCards=10, firstBatchDone="0/10"

## 下一条命令

```bash
cd /Users/ntars/Documents/Github/NovaKit && cargo test -p app --lib && cargo test -p novakit-clipboard && cargo test -p novakit-plugin && cargo test -p novakit-media
```

- **成功判据**：`89 passed; 0 failed`（退出码 0）

## 未决 openItems（详见 `docs/STATE.json` §4，共 16 条）

1. T-M1-03/04/T-M3-02/T-M3-03 真机手记待人工点验
2. `tool/ui-selftest.ts` 未纳入 CI（手工 esbuild + node）
3. media/clipboard 业务实现仍只做入参校验（image compress/view/batch 待后续）
4. cmd_image_batch 的进度只在返回报告里，未发 Tauri 事件（契约没定义事件频道）
5. sys_picker 只做颜色模型规范化；真屏幕取色需 NSColorSampler → objc2 依赖待 §7 审批
6. sys_capture 在本机无屏幕录制授权时返回 4001（TCC 限制）；文字标注只覆盖 5×7 点阵字符集
7. pdf.view 的验收「100 页滚动不卡」只证到解析层（元数据 100 页 3.68ms，上限 512 页可支撑虚拟滚动）
8. pdf.view 只回分页骨架，位图渲染交系统 PDF 能力（符合手册「不内嵌编辑器」）
9. clipboard 只做文本历史；图片剪贴板（set_image/get_image）仍是原 crate 里的假实现
10. app_data_dir 目录创建用 std::fs（SafeFs 无建目录接口）
11. 手册 §6.7.4 锁定 7-Zip 24.09，但官方 macOS 发行版没有 24.09；实际随包 25.01
12. 手册 §6.7.5 的构建参数 --enable-shared=no 不是 ffmpeg configure 的合法写法；实际用 --disable-shared --enable-static
13. ffmpeg x86_64 交叉编译带 --disable-x86asm（本机无 nasm），x86 侧汇编优化缺失
14. 打包后（current_exe 在 .app/Contents/MacOS/）只认 sidecar，缺了直接 3002，不回落 PATH
15. 视频播放交给系统播放器（open），暂停/进度/音量不可程序化控制，调这些返回 3003
16. parse_ffprobe_output 85 行超限（T-M5-04 遗留）→ 已重构为 parse_format_section + parse_stream_blocks

## 错误码冲突（详见 `docs/ERRORS.md`）

- T-M1-02：image「空文件」→1001、plugin NotFound→1005，语义不同但共享错误码空间
- 详见 `docs/ERRORS.md` §1

## C1.x 命令名统一记录

- **重命名映射**（21 条）：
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
  - `sys_picker` → `cmd_sys_picker`（T-M4-05）
  - `sys_capture` → `cmd_sys_capture`（T-M4-06）

- **验证**：`cargo xtask ci` 12/12 PASS（check-ipc: contract=52 rust=52 registered=52 invokes=1）

## 阻塞

- 无。所有手册卡片已完成，`cargo xtask ci` 12/12 全绿。
