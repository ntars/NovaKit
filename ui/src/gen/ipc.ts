// SPDX-License-Identifier: MIT
// 此文件由 `cargo xtask gen-ts` 从 contracts/ipc.json 与 contracts/tools.json 生成——不要手改。
// 改契约后重新生成；`cargo xtask check-ipc` 会抓生成物漂移。

/** 参数类型标记，取值与 contracts/ipc.json 的 params 一一对应 */
export type IpcParamType = "string" | "number" | "boolean" | "object" | "array";

/** 全部 IPC 命令名（唯一入口：#[tauri::command]） */
export type IpcCommandName =
  | "cmd_tool_run"
  | "cmd_job_start"
  | "cmd_job_cancel"
  | "cmd_sys_ping"
  | "cmd_settings_get"
  | "cmd_settings_set"
  | "cmd_sys_about"
  | "cmd_components_list"
  | "cmd_diag_export"
  | "cmd_sys_info"
  | "cmd_process_list"
  | "cmd_process_kill"
  | "cmd_clipboard_history"
  | "cmd_clipboard_set"
  | "cmd_clipboard_clear"
  | "cmd_notes_list"
  | "cmd_notes_create"
  | "cmd_notes_delete"
  | "cmd_notes_export"
  | "cmd_file_rename"
  | "cmd_file_dupes"
  | "cmd_file_hash"
  | "cmd_file_split"
  | "cmd_file_merge"
  | "cmd_file_disk"
  | "cmd_file_diff"
  | "cmd_file_search"
  | "cmd_file_fixname"
  | "cmd_file_archive"
  | "cmd_file_preview"
  | "cmd_image_view"
  | "cmd_image_convert"
  | "cmd_image_compress"
  | "cmd_image_batch"
  | "cmd_sys_picker"
  | "cmd_sys_capture"
  | "cmd_text_editor"
  | "cmd_text_markdown"
  | "cmd_text_textkit"
  | "cmd_pdf_view"
  | "cmd_text_json"
  | "cmd_text_codec"
  | "cmd_media_player"
  | "cmd_media_transcode"
  | "cmd_media_info"
  | "cmd_text_regex"
  | "cmd_text_timestamp"
  | "cmd_text_qr"
  | "cmd_text_color"
  | "cmd_dev_http"
  | "cmd_dev_calc"
  | "cmd_dev_password"
;

/** 每条命令的参数表；无参数命令为 Record<string, never> */
export interface IpcParamsMap {
  "cmd_tool_run": { "input": "object"; "toolId": "string" };
  "cmd_job_start": { "spec": "object"; "toolId": "string" };
  "cmd_job_cancel": { "jobId": "string" };
  "cmd_sys_ping": Record<string, never>;
  "cmd_settings_get": Record<string, never>;
  "cmd_settings_set": { "settings": "object" };
  "cmd_sys_about": Record<string, never>;
  "cmd_components_list": Record<string, never>;
  "cmd_diag_export": Record<string, never>;
  "cmd_sys_info": Record<string, never>;
  "cmd_process_list": Record<string, never>;
  "cmd_process_kill": { "pid": "number" };
  "cmd_clipboard_history": Record<string, never>;
  "cmd_clipboard_set": { "text": "string" };
  "cmd_clipboard_clear": { "keepPinned": "boolean" };
  "cmd_notes_list": Record<string, never>;
  "cmd_notes_create": { "body": "string"; "title": "string" };
  "cmd_notes_delete": { "id": "string" };
  "cmd_notes_export": Record<string, never>;
  "cmd_file_rename": { "files": "array"; "rules": "object" };
  "cmd_file_dupes": { "root": "string" };
  "cmd_file_hash": { "algorithm": "string"; "path": "string" };
  "cmd_file_split": { "path": "string"; "size": "number" };
  "cmd_file_merge": { "files": "array" };
  "cmd_file_disk": { "root": "string" };
  "cmd_file_diff": { "file1": "string"; "file2": "string" };
  "cmd_file_search": { "query": "string"; "root": "string" };
  "cmd_file_fixname": { "confirm": "string"; "root": "string" };
  "cmd_file_archive": { "action": "string"; "files": "array" };
  "cmd_file_preview": { "archivePath": "string" };
  "cmd_image_view": { "path": "string"; "resize": "number"; "rotate": "number" };
  "cmd_image_convert": { "background": "object"; "files": "array"; "format": "string"; "quality": "number" };
  "cmd_image_compress": { "maxSize": "number"; "path": "string"; "quality": "number" };
  "cmd_image_batch": { "files": "array"; "ops": "object" };
  "cmd_sys_picker": Record<string, never>;
  "cmd_sys_capture": Record<string, never>;
  "cmd_text_editor": { "path": "string" };
  "cmd_text_markdown": { "path": "string" };
  "cmd_text_textkit": { "input": "string" };
  "cmd_pdf_view": { "path": "string" };
  "cmd_text_json": { "input": "string" };
  "cmd_text_codec": { "input": "string" };
  "cmd_media_player": { "path": "string" };
  "cmd_media_transcode": { "path": "string" };
  "cmd_media_info": { "path": "string" };
  "cmd_text_regex": { "input": "string" };
  "cmd_text_timestamp": { "timestamp": "number" };
  "cmd_text_qr": { "input": "string" };
  "cmd_text_color": { "input": "string" };
  "cmd_dev_http": { "method": "string"; "url": "string" };
  "cmd_dev_calc": { "expression": "string" };
  "cmd_dev_password": Record<string, never>;
}

/** 每条命令的返回类型名（结构体在 Rust 侧定义，TS 具体化见 C1.5 的 app/ipc.ts） */
export interface IpcReturnsMap {
  "cmd_tool_run": "ToolResult";
  "cmd_job_start": "JobResult";
  "cmd_job_cancel": "CancelResult";
  "cmd_sys_ping": "PingResult";
  "cmd_settings_get": "SettingsResult";
  "cmd_settings_set": "SettingsResult";
  "cmd_sys_about": "AboutResult";
  "cmd_components_list": "ComponentsResult";
  "cmd_diag_export": "DiagResult";
  "cmd_sys_info": "SysInfoResult";
  "cmd_process_list": "ProcessResult";
  "cmd_process_kill": "KillResult";
  "cmd_clipboard_history": "ClipboardResult";
  "cmd_clipboard_set": "ClipboardResult";
  "cmd_clipboard_clear": "ClipboardResult";
  "cmd_notes_list": "NotesResult";
  "cmd_notes_create": "NotesResult";
  "cmd_notes_delete": "NotesResult";
  "cmd_notes_export": "NotesResult";
  "cmd_file_rename": "RenameResult";
  "cmd_file_dupes": "DupesResult";
  "cmd_file_hash": "HashResult";
  "cmd_file_split": "SplitResult";
  "cmd_file_merge": "MergeResult";
  "cmd_file_disk": "DiskResult";
  "cmd_file_diff": "DiffResult";
  "cmd_file_search": "SearchResult";
  "cmd_file_fixname": "FixNameResult";
  "cmd_file_archive": "ArchiveResult";
  "cmd_file_preview": "PreviewResult";
  "cmd_image_view": "ImageViewResult";
  "cmd_image_convert": "ConvertResult";
  "cmd_image_compress": "CompressResult";
  "cmd_image_batch": "BatchResult";
  "cmd_sys_picker": "PickerResult";
  "cmd_sys_capture": "CaptureResult";
  "cmd_text_editor": "EditorResult";
  "cmd_text_markdown": "MarkdownResult";
  "cmd_text_textkit": "TextKitResult";
  "cmd_pdf_view": "PdfResult";
  "cmd_text_json": "JsonResult";
  "cmd_text_codec": "CodecResult";
  "cmd_media_player": "PlayerResult";
  "cmd_media_transcode": "TranscodeResult";
  "cmd_media_info": "MediaInfoResult";
  "cmd_text_regex": "RegexResult";
  "cmd_text_timestamp": "TimestampResult";
  "cmd_text_qr": "QrResult";
  "cmd_text_color": "ColorResult";
  "cmd_dev_http": "HttpResult";
  "cmd_dev_calc": "CalcResult";
  "cmd_dev_password": "PasswordResult";
}

export interface IpcCommandSpec {
  readonly name: IpcCommandName;
  readonly params: Readonly<Record<string, IpcParamType>>;
  readonly returns: string;
}

export const IPC_COMMANDS: readonly IpcCommandSpec[] = [
  { name: "cmd_tool_run", params: { "input": "object", "toolId": "string" }, returns: "ToolResult" },
  { name: "cmd_job_start", params: { "spec": "object", "toolId": "string" }, returns: "JobResult" },
  { name: "cmd_job_cancel", params: { "jobId": "string" }, returns: "CancelResult" },
  { name: "cmd_sys_ping", params: {}, returns: "PingResult" },
  { name: "cmd_settings_get", params: {}, returns: "SettingsResult" },
  { name: "cmd_settings_set", params: { "settings": "object" }, returns: "SettingsResult" },
  { name: "cmd_sys_about", params: {}, returns: "AboutResult" },
  { name: "cmd_components_list", params: {}, returns: "ComponentsResult" },
  { name: "cmd_diag_export", params: {}, returns: "DiagResult" },
  { name: "cmd_sys_info", params: {}, returns: "SysInfoResult" },
  { name: "cmd_process_list", params: {}, returns: "ProcessResult" },
  { name: "cmd_process_kill", params: { "pid": "number" }, returns: "KillResult" },
  { name: "cmd_clipboard_history", params: {}, returns: "ClipboardResult" },
  { name: "cmd_clipboard_set", params: { "text": "string" }, returns: "ClipboardResult" },
  { name: "cmd_clipboard_clear", params: { "keepPinned": "boolean" }, returns: "ClipboardResult" },
  { name: "cmd_notes_list", params: {}, returns: "NotesResult" },
  { name: "cmd_notes_create", params: { "body": "string", "title": "string" }, returns: "NotesResult" },
  { name: "cmd_notes_delete", params: { "id": "string" }, returns: "NotesResult" },
  { name: "cmd_notes_export", params: {}, returns: "NotesResult" },
  { name: "cmd_file_rename", params: { "files": "array", "rules": "object" }, returns: "RenameResult" },
  { name: "cmd_file_dupes", params: { "root": "string" }, returns: "DupesResult" },
  { name: "cmd_file_hash", params: { "algorithm": "string", "path": "string" }, returns: "HashResult" },
  { name: "cmd_file_split", params: { "path": "string", "size": "number" }, returns: "SplitResult" },
  { name: "cmd_file_merge", params: { "files": "array" }, returns: "MergeResult" },
  { name: "cmd_file_disk", params: { "root": "string" }, returns: "DiskResult" },
  { name: "cmd_file_diff", params: { "file1": "string", "file2": "string" }, returns: "DiffResult" },
  { name: "cmd_file_search", params: { "query": "string", "root": "string" }, returns: "SearchResult" },
  { name: "cmd_file_fixname", params: { "confirm": "string", "root": "string" }, returns: "FixNameResult" },
  { name: "cmd_file_archive", params: { "action": "string", "files": "array" }, returns: "ArchiveResult" },
  { name: "cmd_file_preview", params: { "archivePath": "string" }, returns: "PreviewResult" },
  { name: "cmd_image_view", params: { "path": "string", "resize": "number", "rotate": "number" }, returns: "ImageViewResult" },
  { name: "cmd_image_convert", params: { "background": "object", "files": "array", "format": "string", "quality": "number" }, returns: "ConvertResult" },
  { name: "cmd_image_compress", params: { "maxSize": "number", "path": "string", "quality": "number" }, returns: "CompressResult" },
  { name: "cmd_image_batch", params: { "files": "array", "ops": "object" }, returns: "BatchResult" },
  { name: "cmd_sys_picker", params: {}, returns: "PickerResult" },
  { name: "cmd_sys_capture", params: {}, returns: "CaptureResult" },
  { name: "cmd_text_editor", params: { "path": "string" }, returns: "EditorResult" },
  { name: "cmd_text_markdown", params: { "path": "string" }, returns: "MarkdownResult" },
  { name: "cmd_text_textkit", params: { "input": "string" }, returns: "TextKitResult" },
  { name: "cmd_pdf_view", params: { "path": "string" }, returns: "PdfResult" },
  { name: "cmd_text_json", params: { "input": "string" }, returns: "JsonResult" },
  { name: "cmd_text_codec", params: { "input": "string" }, returns: "CodecResult" },
  { name: "cmd_media_player", params: { "path": "string" }, returns: "PlayerResult" },
  { name: "cmd_media_transcode", params: { "path": "string" }, returns: "TranscodeResult" },
  { name: "cmd_media_info", params: { "path": "string" }, returns: "MediaInfoResult" },
  { name: "cmd_text_regex", params: { "input": "string" }, returns: "RegexResult" },
  { name: "cmd_text_timestamp", params: { "timestamp": "number" }, returns: "TimestampResult" },
  { name: "cmd_text_qr", params: { "input": "string" }, returns: "QrResult" },
  { name: "cmd_text_color", params: { "input": "string" }, returns: "ColorResult" },
  { name: "cmd_dev_http", params: { "method": "string", "url": "string" }, returns: "HttpResult" },
  { name: "cmd_dev_calc", params: { "expression": "string" }, returns: "CalcResult" },
  { name: "cmd_dev_password", params: {}, returns: "PasswordResult" },
];

export const IPC_COMMAND_COUNT = 52;

/** 工具清单（从 contracts/tools.json 生成；数组顺序即界面展示顺序） */
export type ToolTier = "T0" | "T1" | "T2" | "T3";

export interface ToolSpec {
  readonly id: string;
  readonly title: string;
  readonly tier: ToolTier;
}

export const TOOL_ENTRIES: readonly ToolSpec[] = [
  { id: "file.rename", title: "批量重命名", tier: "T0" },
  { id: "file.dupes", title: "重复文件查找", tier: "T0" },
  { id: "file.hash", title: "哈希校验", tier: "T0" },
  { id: "file.split", title: "文件分割/合并", tier: "T0" },
  { id: "file.disk", title: "磁盘空间分析", tier: "T0" },
  { id: "file.diff", title: "文本比较", tier: "T0" },
  { id: "file.search", title: "文件名搜索", tier: "T0" },
  { id: "file.fixname", title: "文件名编码修复", tier: "T0" },
  { id: "file.archive", title: "解压/压缩", tier: "T2" },
  { id: "file.preview", title: "压缩包预览", tier: "T2" },
  { id: "image.view", title: "图片查看", tier: "T0" },
  { id: "image.convert", title: "格式转换", tier: "T0" },
  { id: "image.compress", title: "图片压缩", tier: "T0" },
  { id: "image.batch", title: "图片批处理", tier: "T0" },
  { id: "sys.picker", title: "屏幕取色", tier: "T1" },
  { id: "sys.capture", title: "截图标注", tier: "T1" },
  { id: "text.editor", title: "纯文本编辑器", tier: "T0" },
  { id: "text.markdown", title: "Markdown 编辑/预览", tier: "T0" },
  { id: "text.textkit", title: "文本工具箱", tier: "T0" },
  { id: "pdf.view", title: "PDF 概览", tier: "T1" },
  { id: "text.json", title: "JSON 格式化", tier: "T0" },
  { id: "text.codec", title: "编码转换", tier: "T0" },
  { id: "media.player", title: "音视频播放", tier: "T1" },
  { id: "media.transcode", title: "音视频转码", tier: "T2" },
  { id: "media.info", title: "媒体信息", tier: "T2" },
  { id: "text.regex", title: "正则测试", tier: "T0" },
  { id: "text.timestamp", title: "时间戳/时区", tier: "T0" },
  { id: "text.qr", title: "二维码", tier: "T0" },
  { id: "text.color", title: "颜色转换", tier: "T0" },
  { id: "dev.http", title: "简易 API 调试", tier: "T0" },
  { id: "dev.calc", title: "计算器/单位换算", tier: "T0" },
  { id: "dev.password", title: "密码生成", tier: "T0" },
  { id: "sys.clipboard", title: "剪贴板历史", tier: "T1" },
  { id: "sys.notes", title: "便签/待办", tier: "T0" },
  { id: "sys.sysinfo", title: "系统信息", tier: "T1" },
  { id: "sys.process", title: "进程管理", tier: "T1" },
];

export const TOOL_IDS: readonly string[] = TOOL_ENTRIES.map((t) => t.id);

export const TOOL_COUNT = 36;
