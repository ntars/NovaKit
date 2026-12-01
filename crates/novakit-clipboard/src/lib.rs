// SPDX-License-Identifier: Apache-2.0

pub mod clipboard;
pub mod history;
pub mod system;

pub use novakit_core::error::NkError;

pub type Result<T> = std::result::Result<T, NkError>;

/// 1001 INVALID_INPUT：写入数据为空或不合法（原 `ClipboardError::InvalidData`）。
#[must_use]
pub fn invalid_input(message: impl Into<String>) -> NkError {
    NkError::new(1001).with_message(message)
}

/// 2003 CLIPBOARD_ACCESS_DENIED：剪贴板不可用或被拒绝（原 `ClipboardError::NotAvailable` / `PermissionDenied`）。
#[must_use]
pub fn clipboard_denied() -> NkError {
    NkError::new(2003)
}

/// 2001 PERMISSION_DENIED：系统权限不足。
#[must_use]
pub fn permission_denied() -> NkError {
    NkError::new(2001)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_codes_are_contractual() {
        let err = clipboard_denied();
        assert_eq!(err.code, 2003);
        assert_eq!(err.name, "CLIPBOARD_ACCESS_DENIED");
        assert_eq!(invalid_input("文本为空").code, 1001);
        assert_eq!(permission_denied().code, 2001);
    }
}
