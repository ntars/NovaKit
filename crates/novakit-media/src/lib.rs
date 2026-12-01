// SPDX-License-Identifier: Apache-2.0

pub mod component;
pub mod player;
pub mod transcode;
pub mod info;

pub use novakit_core::error::NkError;

pub type Result<T> = std::result::Result<T, NkError>;

/// 1001 INVALID_INPUT：路径、格式或参数不合法（原 `MediaError::InvalidFormat`）。
#[must_use]
pub fn invalid_input(message: impl Into<String>) -> NkError {
    NkError::new(1001).with_message(message)
}

/// 3001 COMPONENT_NOT_FOUND：随包组件缺失（原 `MediaError::ComponentNotFound`）。
#[must_use]
pub fn component_missing(message: impl Into<String>) -> NkError {
    NkError::new(3001).with_message(message)
}

/// 2001 PERMISSION_DENIED（原 `MediaError::PermissionDenied`）。
#[must_use]
pub fn permission_denied() -> NkError {
    NkError::new(2001)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_codes_are_contractual() {
        let err = component_missing("ffmpeg");
        assert_eq!(err.code, 3001);
        assert_eq!(err.name, "COMPONENT_NOT_FOUND");
        assert!(err.message.contains("ffmpeg"));
        assert_eq!(invalid_input("空路径").code, 1001);
        assert_eq!(permission_denied().code, 2001);
    }
}
