// SPDX-License-Identifier: Apache-2.0

pub mod codec;
pub mod compare;
pub mod editor;
pub mod json;
pub mod markdown;
pub mod regex_tool;
pub mod xml;

pub use novakit_core::error::NkError;

pub type Result<T> = std::result::Result<T, NkError>;

/// 1001 INVALID_INPUT：输入形态或内容不合法（原 `TextError::EmptyInput` / `InvalidEncoding`）。
#[must_use]
pub fn invalid_input(message: impl Into<String>) -> NkError {
    NkError::new(1001).with_message(message)
}

/// 1003 NOT_FOUND：按路径取不到文件（原 `TextError::FileNotFound`）。
#[must_use]
pub fn not_found(message: impl Into<String>) -> NkError {
    NkError::new(1003).with_message(message)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_codes_are_contractual() {
        assert_eq!(invalid_input("空").code, 1001);
        assert_eq!(invalid_input("空").name, "INVALID_INPUT");
        assert_eq!(not_found("/x").code, 1003);
        assert_eq!(not_found("/x").name, "NOT_FOUND");
        assert!(invalid_input("空").action.contains("输入"));
    }
}
