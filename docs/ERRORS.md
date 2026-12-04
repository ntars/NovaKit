# 错误码冲突记录（ERRORS.md）

> §1：T-M1-02 错误码语义挤占。

## 1. T-M1-02：1001 INVALID_INPUT 语义挤占

`1001 INVALID_INPUT` 被多个 crate 用于不同语义：

| Crate | 场景 | 示例 message |
|-------|------|-------------|
| novakit-text | 空输入 / 编码不合法 | `EmptyInput` → "空" |
| novakit-image | 空文件 / 格式不合法 | `InvalidFormat` → "空文件" |
| novakit-file | 路径形态不合法 | `InvalidPath` → "坏路径" |
| novakit-clipboard | 写入数据为空或不合法 | `InvalidData` → "文本为空" |
| novakit-media | 路径、格式或参数不合法 | `InvalidFormat` → "空路径" |

**问题**：前端收到 1001 时无法区分是「文件为空」「格式不支持」还是「路径非法」。

**建议**：在 message 字段中明确语义（当前已部分做到），或引入子码（如 1001.1、1001.2）。

## 2. T-M1-02：1005 TOOL_NOT_FOUND 语义挤占

`novakit-plugin` 用 `1005 TOOL_NOT_FOUND` 表示「插件未注册/未安装」。

**问题**：错误码名 `TOOL_NOT_FOUND` 暗示「工具不存在」，但实际语义是「插件未注册」。前端可能误判为「该工具 ID 拼写错误」而非「需要安装插件」。

**建议**：在 message 中明确区分「未注册」与「拼写错误」。

## 3. 其他已知错误码分配

| 码 | 名称 | 使用方 |
|---|------|-------|
| 1001 | INVALID_INPUT | text, image, file, clipboard, media |
| 1003 | NOT_FOUND | text (compare), file (hash) |
| 1005 | TOOL_NOT_FOUND | plugin |
| 2001 | READ_ERROR | core (safe_fs) |
| 3001 | NOT_IMPLEMENTED | media (transcode stubs) |
| 3002 | SIDEcar_NOT_FOUND | app (sidecar resolution) |
| 3003 | PLAYER_CONTROL_UNAVAILABLE | media (system player limitation) |
| 4001 | TCC_DENIED | sys (macOS permissions) |
