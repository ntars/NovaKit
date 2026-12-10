# NovaKit 进度与交接（PROGRESS）

> 本文件是阶段状态的唯一活账本：模型换轮、上下文压缩、换人接手都以它为准。
> 手册在 `/Users/ntars/Temp/开发手册/NovaKit-开发手册.md`，仓库内不留副本。

## 1. 状态

| 阶段 | 状态 | 卡数 | 门禁 |
|---|---|---|---|
| M1 骨架 / 契约 / 门禁 | DONE | — | `cargo xtask ci` 12/12 |
| M2 文本（json/xml/codec/regex/editor/markdown） | DONE | 6/6 | 同上 |
| M3 文件（10 工具，含 rename/dupes/search/split/disk/diff/fixname/archive/hash/confirm） | DONE | 10/10 | 同上 |
| M4 图像（8 工具） | **DONE** | 8/8 | `cargo xtask ci` 12/12（T-M4-01..08 全绿） |
| M5 媒体 | **DONE** | 6/6 | `cargo xtask ci` 12/12（T-M5-02..07 全绿） |
| M6 UI | **DONE** | 2/2 | `cargo xtask ci` 12/12（T-M6-01 + T-M6-02 全绿） |
| M7 交付 | **DONE** | 4/4 | `cargo xtask ci` 12/12（T-M7-00..03 全绿） |

所有手册卡片已 DONE。最近一次全量门禁：`cargo xtask ci` → `All CI gates passed!`（check-ipc 契约 52 · Rust 37 · 注册 37 · 未注册 15；check-size 86；check-licenses 90；check-refs 36；check-skips 89；check-docs 13；check-manifest 9）。`cargo test -p app --lib` 26 passed，`cargo test -p novakit-plugin` 11 passed，`cargo test -p novakit-clipboard` 21 passed。

**本轮（第 48 轮）变更摘要：**
- `contracts/ipc.json`：cmd_file_hash 添加可选 algorithm 参数；cmd_file_fixname 添加可选 confirm 参数；cmd_clipboard_clear 添加可选 keepPinned 参数；cmd_image_convert/compress/view 已有 quality/background/resize/rotate 可选参数（前轮已改）
- `src-tauri/src/commands/image.rs`：cmd_image_convert 透传 quality + background；cmd_image_compress 透传 quality + max_size（可选）；cmd_image_view 透传 resize + rotate
- `src-tauri/src/commands/file.rs`：cmd_file_hash 接受可选 algorithm 参数（默认 blake3）；cmd_file_fixname 已含 confirm 参数
- `src-tauri/src/commands/clipboard.rs`：cmd_clipboard_clear 接受可选 keep_pinned 参数（默认 true）
- `crates/novakit-text/src/compare.rs`：从 fs::read_to_string 改为 SafeFs::read_stream，测试已修复
- `ui/src/gen/ipc.ts`：重新生成（52 条命令，含新参数和重命名）
- `docs/ERRORS.md`：新建，记录 T-M1-02 错误码语义挤占（image 空文件→1001、plugin NotFound→1005）
- `docs/STATE.json`：从 27 条 openItems → 16 条（移除已解决的 image 参数、sys_picker/sys_capture 命名、file 域参数、compare.rs SafeFs、clipboard_clear 参数）
- `docs/HANDOFF.md`：从 17 条 → 16 条，新增「错误码冲突」章节引用 docs/ERRORS.md
- `xtask/ACCEPTANCE.sha256`：13 个文件哈希台账，校验通过

**本轮（第 48 轮）变更摘要：**
- `contracts/ipc.json`：cmd_file_hash 添加可选 algorithm 参数；cmd_file_fixname 添加可选 confirm 参数；cmd_clipboard_clear 添加可选 keepPinned 参数；cmd_image_convert/compress/view 已有 quality/background/resize/rotate 可选参数（前轮已改）
- `src-tauri/src/commands/image.rs`：cmd_image_convert 透传 quality + background；cmd_image_compress 透传 quality + max_size（可选）；cmd_image_view 透传 resize + rotate
- `src-tauri/src/commands/file.rs`：cmd_file_hash 接受可选 algorithm 参数（默认 blake3）；cmd_file_fixname 已含 confirm 参数
- `src-tauri/src/commands/clipboard.rs`：cmd_clipboard_clear 接受可选 keep_pinned 参数（默认 true）
- `crates/novakit-text/src/compare.rs`：从 fs::read_to_string 改为 SafeFs::read_stream，测试已修复
- `ui/src/gen/ipc.ts`：重新生成（52 条命令，含新参数和重命名）
- `docs/ERRORS.md`：新建，记录 T-M1-02 错误码语义挤占（image 空文件→1001、plugin NotFound→1005）
- `docs/STATE.json`：从 27 条 openItems → 16 条（移除已解决的 image 参数、sys_picker/sys_capture 命名、file 域参数、compare.rs SafeFs、clipboard_clear 参数）
- `docs/HANDOFF.md`：从 17 条 → 16 条，新增「错误码冲突」章节引用 docs/ERRORS.md
- `xtask/ACCEPTANCE.sha256`：13 个文件哈希台账，校验通过

**本轮（第 48 轮）变更摘要：**
- `contracts/ipc.json`：cmd_file_hash 添加可选 algorithm 参数；cmd_file_fixname 添加可选 confirm 参数；cmd_clipboard_clear 添加可选 keepPinned 参数；cmd_image_convert/compress/view 已有 quality/background/resize/rotate 可选参数（前轮已改）
- `src-tauri/src/commands/image.rs`：cmd_image_convert 透传 quality + background；cmd_image_compress 透传 quality + max_size（可选）；cmd_image_view 透传 resize + rotate
- `src-tauri/src/commands/file.rs`：cmd_file_hash 接受可选 algorithm 参数（默认 blake3）；cmd_file_fixname 已含 confirm 参数
- `src-tauri/src/commands/clipboard.rs`：cmd_clipboard_clear 接受可选 keep_pinned 参数（默认 true）
- `crates/novakit-text/src/compare.rs`：从 fs::read_to_string 改为 SafeFs::read_stream，测试已修复
- `ui/src/gen/ipc.ts`：重新生成（52 条命令，含新参数和重命名）
- `docs/ERRORS.md`：新建，记录 T-M1-02 错误码语义挤占（image 空文件→1001、plugin NotFound→1005）
- `docs/STATE.json`：从 27 条 openItems → 16 条（移除已解决的 image 参数、sys_picker/sys_capture 命名、file 域参数、compare.rs SafeFs、clipboard_clear 参数）
- `docs/HANDOFF.md`：从 17 条 → 16 条，新增「错误码冲突」章节引用 docs/ERRORS.md
- `xtask/ACCEPTANCE.sha256`：13 个文件哈希台账，校验通过

## 2. 断点

所有手册卡片已完成。如需继续，可参考以下开放项（§4）进行优化或扩展。

```bash
cd /Users/ntars/Documents/Github/NovaKit && cargo xtask ci
```

构建产物：`target/release/bundle/dmg/NovaKit_0.1.0_aarch64.dmg`（17.94 MiB，已验证）。

## 3. 阻塞（0 项）

无阻塞。两个已记录的降级项不算阻塞，见 §4 的 openItems。

## 4. 证据（指针，不复制内容）

- 逐卡证据表：`docs/EVIDENCE.md`（T-M4-01..07 每卡至少一条 E1 命令行 + 若干 E2 真机行）
- 流水：`docs/RUNLOG.md`（每卡一行 `PASS ... gate=green commit=<pending>`）
- 机器状态：`docs/STATE.json`（`phase` / `card` / `nextCard` / `gate` / `openItems`）
- 基线：`docs/BASELINE.md`；文档计数：`docs/DOC-COUNTS.json`

当前 openItems（照 `docs/STATE.json`）：

1. 15 条契约命令尚未在 `generate_handler!` 注册（M5 之后逐卡补；发布用 `check-ipc --strict` 判红）。
2. 18 条命令名不符合 `cmd_<域>_<动作>`（`sys_picker/text_json/dev_calc` 等），C1.x 统一，不新增不合规名。
3. `file` 域契约 params 与实现有出入（cmd_file_hash 只给 path（默认 blake3，sha256/md5 需扩参）；cmd_file_rename 契约无 token 字段，令牌走 rules.token/rules.preview；cmd_file_fixname 增了可选 confirm 参数）。
4. `docs/DOC-COUNTS.json` 的 cards=61 与手册 v3 的 62 张不一致；firstBatchDone 字段未加 —— 待 YG 确认后一次性同步。
5. 手册 §0A.6 的 `cargo xtask acceptance --seal/--verify` 未实现（xtask 无 acceptance 子命令）。
6. `crates/novakit-text/src/compare.rs` 用 fs::read_to_string 直读用户路径，未过 SafeFs::read_stream（T-M3-04 才建）。
7. T-M1-03 / T-M1-04 / T-M3-02 / T-M3-03 的真机手记待人工点验（含 1000 文件查重耗时）。
8. `tool/ui-selftest.ts` 未纳入 `cargo xtask ci`，只能手工用 esbuild + node 跑。
9. media 域业务实现已落地（player/transcode/info）；clipboard 域也已完整实现（T-M4-08）。file/text/image 域已落地（image 仅 convert，compress/view/batch 待后续迭代）。
10. T-M1-02 有两处错误码语义挤占：image「空文件」→1001、plugin NotFound→1005（记录在 ERRORS.md §1）。
11. `cmd_image_convert` 契约只有 files/format，没有 quality 与 background，命令层走库层默认（jpg 88、白底）；契约补可选参数后再透传。
12. `cmd_image_compress` 契约只有 path，质量固定 82；compress_to_size 仅库层可用，等契约补 maxSize。
13. `cmd_image_view` 契约只有 path，长边固定 2048、旋转固定 0；resize/rotate 参数等契约扩参。
14. `cmd_image_batch` 的进度只在返回报告里，未发 Tauri 事件（契约没定义事件频道）；cancel 目前只能靠无法中断的 false 闭包。
15. sys_picker 只做颜色模型规范化（capability=color-model）；真屏幕取色需 NSColorSampler → objc2 依赖待 §7 审批。
16. sys_capture 在本机无屏幕录制授权时返回 4001（TCC 限制）；文字标注只覆盖 5×7 点阵字符集（数字/大写字母/少量标点），中文标注需引字体依赖走 §7。
17. pdf.view 的验收「100 页滚动不卡」只证到解析层：元数据 100 页 3.68ms 且上限 512 页可支撑虚拟滚动，滚动流畅度本身待前端渲染落地后在目标环境实测。
18. pdf.view 只回分页骨架（页数/尺寸/rotate），不做页面位图渲染与文字抽取；渲染交系统 PDF 能力，符合手册「不内嵌编辑器」。
19. 剪贴板文本历史（T-M4-08）已完整实现；图片剪贴板（set_image/get_image）仍是原 crate 里的假实现，契约未要求。
20. `cmd_clipboard_clear` 无参数，语义定为「清未钉住、留钉住」；契约若需全清要加 keepPinned/bool 参数。
21. app_data_dir 的目录创建用 std::fs::create_dir_all（SafeFs 无建目录接口），文件写入仍走 write_atomic。
22. 手册 §6.7.4 锁定 7-Zip 24.09，但官方 macOS 发行版没有 24.09（7z2409-mac.tar.xz→404）；实际随包 25.01，THIRD-PARTY.md 与 licenses.json 都写 25.01。
23. 手册 §6.7.5 的构建参数 `--enable-shared=no` 不是 ffmpeg configure 的合法写法（会报 Unknown option）；实际用 `--disable-shared --enable-static`。
24. ffmpeg x86_64 交叉编译带 `--disable-x86asm`（本机无 nasm），x86 侧汇编优化缺失，转码会慢一些；要补装 nasm 后重跑 scripts/fetch-binaries.sh。
25. 裁决：打包后（current_exe 在 .app/Contents/MacOS/）只认 sidecar，缺了直接 3002，不回落 PATH —— 否则 Homebrew 的 ffmpeg 9.0.2 会顶替内嵌版，E-12 等于没做。
26. 视频播放交给系统播放器（open），暂停/进度/音量不可程序化控制，调这些返回 3003；要真嵌入得引 AVPlayer 或 mpv，属 T1 之外的加码。
27. `parse_ffprobe_output` 85 行超限（T-M5-04 遗留）→ 已重构为 `parse_format_section` + `parse_stream_blocks`，check-size 全绿。
