NovaKit — 离线桌面工具集
Copyright (c) 2026 星玖工作室 Ntarstudio

本文件回答三个问题：本项目自身归谁、用了别人的什么、再分发时必须保留什么。

================================================================================
一、许可与商标
================================================================================

本项目采用 MIT 许可，全文见根目录 LICENSE。全部源码（Rust、TypeScript、脚本）、
文档、契约与构建配置统一适用，不按目录区分，不存在第二套许可。

  版权所有：Copyright (c) 2026 星玖工作室 Ntarstudio
  项目地址：https://github.com/ntars/NovaKit

  · contracts/、docs/、插件协议 → 同样适用 MIT，不再单列
  · licenses/ → 第三方许可全文原件（ffmpeg、7-Zip），版权归各自权利人
  · 「NovaKit」名称、图标与界面设计 → 保留所有权利，不随代码许可授予

MIT 只给代码权利，不给商标权。修改版不得使用原品牌暗示官方背书，须更换标识或
明确标注为非官方版本。

================================================================================
二、随包分发的第三方可执行组件
================================================================================

以下两个组件随安装包分发（bundled），逐项登记在 tool/licenses.json，许可证全文
随包存放于 licenses/ 目录，均为 LGPL-2.1-or-later：可商用、可再分发，但再分发时
须保留其版权声明与许可全文，且不得以静态链接方式闭源分发。

  · ffmpeg 7.1（版权方：FFmpeg 项目 / Fabrice Bellard 等贡献者）
    - 项目地址：https://ffmpeg.org/
    - 源码地址：https://ffmpeg.org/releases/ffmpeg-7.1.tar.xz
    - 构建参数：--disable-gpl --disable-nonfree --disable-shared --enable-static
    - 许可证：LGPL-2.1-or-later（未启用任何 GPL 或 nonfree 模块）
    - 许可全文：licenses/ffmpeg-LGPL-2.1.txt
    - 用途：媒体转码（media.transcode）与媒体信息读取（media.info）
    - 是否修改：否

  · 7-Zip 25.01（版权方：Igor Pavlov）
    - 项目地址：https://7-zip.org/
    - 源码地址：https://www.7-zip.org/a/7z2501-mac.tar.xz
    - 许可证：LGPL-2.1-or-later（官方 macOS 发行版，未修改）
    - 许可全文：licenses/7zip-LICENSE.txt
    - 用途：压缩包解压/压缩（file.archive）与压缩包预览（file.preview）
    - 是否修改：否

================================================================================
三、构建期与运行时依赖
================================================================================

  · Tauri 2（Apache-2.0 OR MIT）—— 桌面外壳与 IPC
  · Rust 标准库与 Cargo 工具链（MIT OR Apache-2.0）—— 编译器与构建
  · React 18（MIT）—— 界面渲染
  · Vite 5（MIT）—— 前端构建
  · serde / anyhow / thiserror 等 crates.io 依赖 —— 逐个见 Cargo.lock 与
    `cargo metadata`，全部落在 deny.toml 的 allow 白名单内

依赖审查：deny.toml 列出源码依赖的许可白名单，unmaintained / yanked / 安全公告
由 `cargo deny` 拦截；npm 侧由 check-licenses 扫 ui/package-lock.json，出现
GPL / AGPL / SSPL 即红。本项目源码不含 GPL / AGPL / SSPL 系组件。

================================================================================
四、参考实现（仅思路参照，未复制代码）
================================================================================

contracts/tools.json 为每个工具登记了参考实现（repo / commit / license /
files / copied=false）。这些参考仅用于口径与算法思路，本项目的实现均为独立编写，
未复制其源码；对应许可证见各条目的 license 字段。列出主要几项：

  · sharkdp/fd（Apache-2.0）—— 并行 walker 与早剪枝
  · qarmin/czkawka（MIT）—— 三级漏斗去重
  · zcash/blake3（CC0-1.0）—— 并行 Merkle 树哈希
  · mitsuhiko/similar（Apache-2.0）—— Patience 锚点 + Myers diff
  · image-rs/image（Apache-2.0）—— EXIF 方向与重采样
  · shssoichiro/oxipng（MIT）—— 过滤器搜索
  · codemirror/codemirror（MIT）—— Rope 与视口虚拟滚动
  · pulldown-cmark（BSD-2-Clause）—— token 流两趟解析
  · ip7z/7zip（LGPL）—— 中央目录解析与 zip slip 防护

================================================================================
五、再分发要求
================================================================================

使用或再分发本项目时，请一并保留：

  1. 本文件；
  2. 根目录的 LICENSE（MIT）许可全文；
  3. 源文件中已有的版权与许可声明（SPDX 头统一为 MIT）；
  4. 分发安装包时，licenses/ 下的第三方许可全文须随包保留。

================================================================================

本文件最后核对：2026-12-05（许可统一为单一 MIT）
核对范围：tool/licenses.json 的 bundled 段与 licenses/ 全文对账、Cargo.lock 与
ui/package-lock.json 的依赖许可扫描、contracts/tools.json 的参考实现登记。
