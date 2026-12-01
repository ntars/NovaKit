// SPDX-License-Identifier: Apache-2.0

pub mod annotate;
pub mod batch;
pub mod capture;
pub mod compress;
pub mod convert;
pub mod draw;
pub mod font;
pub mod pdf;
pub mod picker;
pub mod resize;
pub mod view;

pub use novakit_core::error::NkError;

pub type Result<T> = std::result::Result<T, NkError>;

/// 1001 INVALID_INPUT：空文件、格式或参数不合法（原 `ImageError::InvalidFormat`，含「空文件」）。
#[must_use]
pub fn invalid_input(message: impl Into<String>) -> NkError {
    NkError::new(1001).with_message(message)
}

/// 1003 NOT_FOUND：按路径取不到图片（原 `ImageError::FileNotFound`）。
#[must_use]
pub fn not_found(message: impl Into<String>) -> NkError {
    NkError::new(1003).with_message(message)
}

/// 2001 PERMISSION_DENIED（原 `ImageError::PermissionDenied`）。
#[must_use]
pub fn permission_denied() -> NkError {
    NkError::new(2001)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_codes_are_contractual() {
        assert_eq!(invalid_input("空文件").code, 1001);
        assert_eq!(not_found("/x.png").code, 1003);
        assert_eq!(permission_denied().code, 2001);
    }
}
