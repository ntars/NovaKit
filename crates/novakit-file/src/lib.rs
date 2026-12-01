// SPDX-License-Identifier: Apache-2.0

pub mod archive;
pub mod diff;
pub mod disk;
pub mod dupes;
pub mod fixname;
pub mod hash;
pub mod list;
pub mod rename;
pub mod search;
pub mod split;

pub use novakit_core::error::NkError;

pub type Result<T> = std::result::Result<T, NkError>;

/// 1002 PATH_ESCAPE：路径逃出允许范围（原 `FileError::PathTraversalAttempt`）。
#[must_use]
pub fn path_escape(path: impl AsRef<std::path::Path>) -> NkError {
    NkError::new(1002).with_message(format!("路径穿越尝试: {}", path.as_ref().display()))
}

/// 1001 INVALID_INPUT：路径形态不合法（原 `FileError::InvalidPath`）。
#[must_use]
pub fn invalid_input(message: impl Into<String>) -> NkError {
    NkError::new(1001).with_message(message)
}

/// 1003 NOT_FOUND：目标不存在（原 `FileError::NotFound`）。
#[must_use]
pub fn not_found(message: impl Into<String>) -> NkError {
    NkError::new(1003).with_message(message)
}

/// 2001 PERMISSION_DENIED：权限不足（原 `FileError::PermissionDenied`）。
#[must_use]
pub fn permission_denied() -> NkError {
    NkError::new(2001)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_codes_are_contractual() {
        assert_eq!(path_escape("/etc/passwd").code, 1002);
        assert_eq!(path_escape("/etc/passwd").name, "PATH_ESCAPE");
        assert_eq!(invalid_input("坏路径").code, 1001);
        assert_eq!(not_found("/x").code, 1003);
        assert_eq!(permission_denied().code, 2001);
    }
}
