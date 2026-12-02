// SPDX-License-Identifier: Apache-2.0

pub mod host;
pub mod protocol;

use serde::{Deserialize, Serialize};

pub use novakit_core::error::NkError;

pub type Result<T> = std::result::Result<T, NkError>;

#[derive(Debug, Deserialize, Serialize)]
pub struct PluginManifest {
    pub name: String,
    pub version: String,
    pub description: String,
    pub author: String,
    /// 插件声明的能力列表（空 = 无任何能力）。
    #[serde(default)]
    pub permissions: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct PluginRequest {
    pub method: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub params: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct PluginResponse {
    pub success: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// 1005 TOOL_NOT_FOUND：插件未注册/未安装（原 `PluginError::NotFound`，语义挤占，见 ERRORS.md）。
#[must_use]
pub fn plugin_missing(message: impl Into<String>) -> NkError {
    NkError::new(1005).with_message(message)
}

/// 5003 PLUGIN_COMMUNICATION_ERROR：协议帧不合法（原 `PluginError::InvalidProtocol`）。
#[must_use]
pub fn plugin_protocol(message: impl Into<String>) -> NkError {
    NkError::new(5003).with_message(message)
}

/// 1001 INVALID_INPUT：入参形态不合法，含 JSON 序列化失败（原 `PluginError::Serde`）。
#[must_use]
pub fn invalid_input(message: impl Into<String>) -> NkError {
    NkError::new(1001).with_message(message)
}

/// 2001 PERMISSION_DENIED（原 `PluginError::PermissionDenied`）。
#[must_use]
pub fn permission_denied() -> NkError {
    NkError::new(2001)
}

/// 序列化失败的统一包装（替代 `impl From<serde_json::Error> for PluginError`）。
#[must_use]
pub fn serde_error(err: impl std::fmt::Display) -> NkError {
    invalid_input(format!("序列化错误: {err}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_manifest_serialization() {
        let manifest = PluginManifest {
            name: "test".to_string(),
            version: "1.0.0".to_string(),
            description: "test plugin".to_string(),
            author: "test".to_string(),
            permissions: Vec::new(),
        };

        let json = serde_json::to_string(&manifest).unwrap();
        assert!(json.contains("\"name\":\"test\""));
    }

    #[test]
    fn test_error_codes_are_contractual() {
        assert_eq!(plugin_missing("x").code, 1005);
        assert_eq!(plugin_protocol("坏帧").code, 5003);
        assert_eq!(serde_error("bad").code, 1001);
        assert_eq!(permission_denied().code, 2001);
    }
}
