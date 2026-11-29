// SPDX-License-Identifier: Apache-2.0

//! `NkError` 的静态表必须与 `contracts/errors.json` 完全一致。
//! 这条测试是「改契约忘了改代码」的唯一拦截点。

use novakit_core::contracts::load_errors;
use novakit_core::error::NkError;

#[test]
fn test_error_table_matches_contract() {
    let entries = load_errors().expect("errors.json 应可解析");
    let known = NkError::known_codes();
    assert_eq!(known.len(), entries.len(), "错误码数量不一致");

    for entry in &entries {
        let code = u16::try_from(entry.code).expect("错误码必须落在 u16 内");
        let err = NkError::new(code);
        assert_eq!(err.code, code);
        assert_eq!(err.name, entry.name, "错误码 {code} 的名字与契约不一致");
        assert_eq!(
            err.message, entry.message,
            "错误码 {code} 的文案与契约不一致"
        );
        assert!(!err.action.is_empty(), "错误码 {code} 缺可执行动作");
        assert!(
            err.action.chars().count() <= 12,
            "错误码 {code} 的 action 超过 12 字：{}",
            err.action
        );
    }
}

#[test]
fn test_unknown_code_degrades_without_panic() {
    let err = NkError::new(9999);
    assert_eq!(err.name, "UNKNOWN");
    assert_eq!(err.code, 9999);
    assert!(!err.message.is_empty());
}

#[test]
fn test_display_and_with_message() {
    let err = NkError::new(1002).with_message("这个路径不在允许范围内：/etc");
    assert_eq!(err.code, 1002);
    assert_eq!(err.name, "PATH_ESCAPE");
    assert!(err.message.contains("/etc"));
    assert_eq!(err.to_string(), "PATH_ESCAPE: 这个路径不在允许范围内：/etc");
}
