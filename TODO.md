# NovaKit 待决清单（TODO）

> 给**人**看的待决清单，不是给模型的。格式固定三列：`[ ] 事项 | 阻塞原因 | 谁来决`。
> 已完成的项不写这里——它写 `docs/STATE.json` 的 evidence 段。

| 状态 | 事项 | 阻塞原因 | 谁来决 |
|---|---|---|---|
| [ ] | `cargo xtask acceptance --seal/--verify` 未实现（手册 §0A.6 验收命令哈希台账） | `cargo xtask --help` 的 11 个子命令里没有 `acceptance`；实现它要新增门禁，属新卡范围 | YG：是否补一张 M0 补丁卡，或并入 T-M7-03 |
| [ ] | `docs/DOC-COUNTS.json` 的 `cards=61` 与手册 v3（§16.5 合计 62，含新增 T-M7-00）不一致；`firstBatchDone` 字段未加 | 仓库未入库手册副本，`check-docs` 只机器求证 4 个 derived 数字；改它需与手册正文逐条对账 | YG：确认 62 后一次性同步（含 `firstBatchDone: 0/10`） |
| [ ] | `AGENTS.md` 不在仓库根（手册附录 D 给的是其全文，§0.6 事实基线按「应有」写的） | 不知道是「该建但没建」还是「只在附录里，不入库」 | YG：要入库就按附录 D 落地，不入库则改手册表述 |
| [ ] | `crates/novakit-text/src/compare.rs:8` 用 `fs::read_to_string` 直读用户路径，未过 `SafeFs` | T-M1-02 范围只是错误类型；改读流要 `SafeFs::read_stream`（T-M3-04 才建） | YG：是否并入 T-M2-06（text.markdown）一并处理 |
| [ ] | 18 条命令名不符合 `cmd_<域>_<动作>`（`sys_picker`/`text_json`/`dev_calc` 等） | 需逐条改契约 + Rust 命令 + 前端 invoke + `gen/ipc.ts`，属 C1.x 统一 | YG：C1.x 前不改名（BASELINE §3 已冻结该欠账） |
| [ ] | 51 条契约命令尚未在 `generate_handler!` 注册 | C1.x–C6.x 逐卡补；发布用 `check-ipc --strict-registration` 判红 | 模型按卡推进，无需人决 |
| [ ] | 6 个工具 crate 的业务实现仍是占位（`format_xml` 用 `replace("><")`、image/media/clipboard 只做入参校验） | 由 M2–M5 各自卡重写；不允许为了消警告填假实现 | 模型按卡推进 |
| [ ] | `crates/novakit-file/src/search.rs` 无深度上限、跟随软链 | T-M3-05 重写 | 模型按 T-M3-05 推进 |
| [ ] | `check-docs` 只机器求证 `tools`/`errors`/`exitCodes`/`licenseFiles` 四项，其余 9 个是登记值 | 仓库不入库手册副本，这是有意的取舍（§9.5） | YG：接受现状即可，无需动作 |
| [ ] | T-M1-03 / T-M1-04 的「真机手记」验收项（点开三个工具、`Cmd+K` 输入 `hash`/`zzz`） | 需要人在 GUI 里点，模型侧无鼠标键盘 | YG：构建后由本人点验并回填 EVIDENCE |
