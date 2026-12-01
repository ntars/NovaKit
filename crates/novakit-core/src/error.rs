// SPDX-License-Identifier: Apache-2.0

//! `NkError`：唯一错误类型（手册附录 D，字段与构造签名不许改名）。
//!
//! 错误码的唯一来源是 `contracts/errors.json`。本文件把那张表复制成 `&'static str` 常量，
//! 由 `error_contract_test.rs` 比对两者一致性——改契约不改这张表，测试会红。

use serde::Serialize;

/// 附录 D 基线：`{name}: {message}` 的 Display 只给日志看，界面只显示 `message`。
#[derive(Debug, Clone, thiserror::Error, Serialize)]
#[error("{name}: {message}")]
pub struct NkError {
    pub code: u16,
    pub name: &'static str,
    pub message: String,
    pub action: String,
}

/// `errors.json` 的静态镜像。
const TABLE: &[(u16, &str, &str)] = &[
    (1001, "INVALID_INPUT", "输入不合法"),
    (1002, "PATH_ESCAPE", "这个路径不在允许范围内"),
    (1003, "NOT_FOUND", "文件不存在"),
    (1004, "TOO_LARGE", "文件过大"),
    (1005, "TOOL_NOT_FOUND", "工具未注册"),
    (1006, "TOOL_ERROR", "工具执行失败"),
    (1007, "TOOL_CANCELLED", "任务已取消"),
    (2001, "PERMISSION_DENIED", "权限不足"),
    (2002, "SCREEN_RECORDING_DENIED", "屏幕录制权限被拒绝"),
    (2003, "CLIPBOARD_ACCESS_DENIED", "剪贴板访问被拒绝"),
    (2004, "SCREEN_CAPTURE_DENIED", "截图权限被拒绝"),
    (3001, "COMPONENT_NOT_FOUND", "组件未找到"),
    (3002, "COMPONENT_VERSION_MISMATCH", "组件版本不匹配"),
    (3003, "COMPONENT_ERROR", "组件执行错误"),
    (3004, "TASK_TIMEOUT", "处理超时"),
    (3005, "TASK_CRASHED", "插件已停止"),
    (4001, "DISK_FULL", "磁盘空间不足"),
    (4002, "MIGRATION_FAILED", "迁移失败"),
    (4003, "DB_ERROR", "数据库错误"),
    (5001, "PLUGIN_INVALID", "插件文件已变更"),
    (5002, "PLUGIN_UNAUTHORIZED", "插件缺少权限"),
    (5003, "PLUGIN_COMMUNICATION_ERROR", "插件通信异常"),
    (5004, "PLUGIN_OUTPUT_TOO_LARGE", "插件输出过大"),
    (5005, "PLUGIN_STARTUP_TIMEOUT", "插件启动失败"),
    (6001, "PLATFORM_UNSUPPORTED", "此平台不支持"),
];

impl NkError {
    /// 按错误码构造。`code` 必须在 `errors.json` 中；未知码退化为 `UNKNOWN`，不 panic。
    #[must_use]
    pub fn new(code: u16) -> Self {
        let (name, message) = TABLE
            .iter()
            .find(|(c, _, _)| *c == code)
            .map(|(_, name, message)| (*name, *message))
            .unwrap_or(("UNKNOWN", "未知错误"));
        Self {
            code,
            name,
            message: message.to_string(),
            action: Self::action_for(code).to_string(),
        }
    }

    /// 覆盖人话文案（用于带上路径、数量等上下文；`code`/`name`/`action` 不变）。
    #[must_use]
    pub fn with_message(self, m: impl Into<String>) -> Self {
        Self {
            message: m.into(),
            ..self
        }
    }

    /// 一个可执行动作（≤12 字），按错误码段给出。`errors.json` 不含该字段，故在此推导。
    #[must_use]
    pub fn action_for(code: u16) -> &'static str {
        match code / 1000 {
            1 => "修改输入",
            2 => "去授权",
            3 => "安装后重试",
            4 => "检查磁盘",
            5 => "重新安装",
            6 => "换个系统",
            _ => "重试",
        }
    }

    /// 契约里的错误码集合，供测试与门禁比对。
    #[must_use]
    pub fn known_codes() -> Vec<u16> {
        TABLE.iter().map(|(code, _, _)| *code).collect()
    }
}

/// `std::io::Error` 的机械映射（手册 6.10 段位：1xxx 输入 / 2xxx 权限 / 4xxx 存储）。
///
/// 各工具 crate 的 `?` 依赖这条通道把 io 错误折进契约码，不再自带第二套错误类型。
impl From<std::io::Error> for NkError {
    fn from(err: std::io::Error) -> Self {
        match err.kind() {
            std::io::ErrorKind::NotFound => Self::new(1003).with_message(err.to_string()),
            std::io::ErrorKind::PermissionDenied => Self::new(2001).with_message(err.to_string()),
            std::io::ErrorKind::StorageFull => Self::new(4001).with_message(err.to_string()),
            _ => Self::new(1006).with_message(err.to_string()),
        }
    }
}
