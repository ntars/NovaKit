# NovaKit 发布检查单（T-M7-03）

> 本文件由 `RELEASE.md` 派生，供人工逐条勾选。每条检查项必须对应具体命令或文件路径。

## 准备阶段

- [x] 代码仓库初始化并提交
  - 命令：`git log --oneline | head -1`
- [x] Rust + Tauri 2 工程搭建完成
  - 命令：`rustc --version && cargo tauri --version`
- [x] `cargo xtask ci` 门禁脚本实现（12 项检查）
  - 命令：`cargo xtask ci`
- [x] BASELINE.md 记录环境状态
  - 路径：`docs/BASELINE.md`
- [x] 实现全部工具模块单测（`cargo test -p app --lib` 全绿）
  - 命令：`cargo test -p app --lib`

## 门禁检查

- [x] `cargo xtask ci` 全部通过（check-ipc / check-ui / check-size / check-licenses / check-refs / check-docs / check-manifest 等）
  - 命令：`cargo xtask ci`
- [x] `cargo test -p app --lib` 全绿（含并行测试隔离）
  - 命令：`cargo test -p app --lib`
- [x] `cargo test -p novakit-plugin` 全绿（含插件生命周期 + 权限拒绝测试）
  - 命令：`cargo test -p novakit-plugin`

## 编译与打包

- [x] `cargo tauri build --release` 通过
  - 命令：`cd src-tauri && cargo tauri build --release`
- [x] macOS dmg 包生成成功（17.94 MiB）
  - 路径：`target/release/bundle/dmg/NovaKit_0.1.0_aarch64.dmg`
- [ ] 签名/不签名 dmg 可正常安装
  - 命令：`hdiutil verify target/release/bundle/dmg/*.dmg`
  - 说明：无 Developer ID 时**不签名**，在分发说明中明确「未签名版本，首次打开需右键→打开」

## 验收测试

- [ ] 冷启动 < 3 秒
  - 命令：`time open NovaKit.app`（实测秒表）
- [ ] 命令面板所有入口可达
  - 操作：`Cmd+K` 打开，逐条点击验证
- [ ] 异常处理完整（空态/忙态/错态）
  - 操作：手动触发各工具异常路径，检查错误提示
- [ ] 文件操作路径穿越防护生效
  - 命令：`grep -rn "SafePath" crates/ --include="*.rs"`（确认全部读写走 SafePath）
- [ ] 外部组件缺失时给出安装指引
  - 命令：`ls target/debug/bundle/macos/NovaKit.app/Contents/MacOS/ | grep -E "ffmpeg|7z"`（确认随包分发）

## 文档与许可

- [x] README.md 版本号同步（0.1.0）
  - 命令：`grep "0\.1" README.md | head -1`
- [x] CHANGELOG.md 版本号同步（0.1.0）
  - 命令：`grep "0\.1" CHANGELOG.md | head -1`
- [x] LICENSE 文件补全（Apache-2.0 + MIT）
  - 路径：`LICENSE`, `contracts/LICENSE-MIT`
- [x] NOTICE 文件补全（含随包分发组件声明 + 参考实现声明）
  - 路径：`NOTICE`
- [x] `tool/licenses.json` bundled 段与 NOTICE 对账（T-M7-00）
  - 命令：`python3 -c "import json; d=json.load(open('tool/licenses.json')); print(f'bundled: {len(d[\"bundled\"])} items')"`

## 发布流程

1. 确认 `cargo xtask ci` 全部通过
   - 命令：`cargo xtask ci`
2. 确认 `cargo test -p app --lib && cargo test -p novakit-plugin` 全绿
   - 命令：`cargo test -p app --lib && cargo test -p novakit-plugin`
3. `cargo tauri build --release` 构建 release 版本
   - 命令：`cd src-tauri && cargo tauri build --release`
4. `hdiutil verify target/release/bundle/dmg/*.dmg` 验证 dmg
   - 命令：`hdiutil verify target/release/bundle/dmg/*.dmg`
5. 上传 dmg 到 GitHub Releases（无签名时注明）
   - 操作：手动上传至 GitHub Releases，标注「未签名」
6. 更新 CHANGELOG.md 对应版本段
   - 操作：编辑 `CHANGELOG.md`，添加新版本段

## 语义化版本规则

- **主版本号（0.x.x）**：API 不兼容变更、命令数量大幅增减
- **次版本号（x.1.x）**：新增功能，向后兼容（如新增一个工具模块）
- **修订号（x.x.1）**：bug 修复、性能优化

当前处于 `0.x` 阶段，API 尚未稳定。首个正式发布（1.0.0）前：

- 每次新增工具模块 → 次版本号 +1（如 0.1.0 → 0.2.0）
- 每次修复 bug → 修订号 +1（如 0.2.0 → 0.2.1）

## 构建命令

```bash
# Debug 版本（开发调试）
cargo tauri build --debug

# Release 版本（发布用）
cargo tauri build --release

# 验证 dmg
hdiutil verify target/release/bundle/dmg/*.dmg
```

## 已知限制

- 当前为骨架版本，尚未集成完整 36 个工具界面
- 需要手动安装外部组件（ffmpeg/7z）才能使用完整功能
- 无 Developer ID 签名，首次打开需右键→打开
