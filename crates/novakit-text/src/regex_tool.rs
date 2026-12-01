// SPDX-License-Identifier: Apache-2.0

//! `regex_tool.rs`（T-M2-04）：正则测试台。
//!
//! 偏移用**字符**下标（不是字节）——用户数的是「第几个字」。
//! 单次最多 `MAX_MATCHES` 条；超出置 `has_more = true`，不静默截断（R-NOVA-11）。
//!
//! 契约 `text_regex` 只有 `input` 一个参数，故约定 `input` 是
//! `{"pattern": "...", "text": "..."}` 的 JSON（见 `src-tauri/src/commands/text.rs`）。

use regex::Regex;
use serde::Serialize;

use crate::Result;

/// 单次返回上限：防一个 `.` 在 1MB 文本上生成海量匹配。
pub const MAX_MATCHES: usize = 1000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RegexMatch {
    pub text: String,
    /// 字符下标（含）。
    pub start: usize,
    /// 字符下标（不含）。
    pub end: usize,
    /// 捕获组 1..n；未参与的组为 `None`。
    pub groups: Vec<Option<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RegexResult {
    pub pattern: String,
    pub matches: Vec<RegexMatch>,
    pub has_more: bool,
}

/// 跑一次正则；非法正则 `1001`，message 带 regex crate 的 `at position N`。
pub fn run(pattern: &str, text: &str) -> Result<RegexResult> {
    let regex =
        Regex::new(pattern).map_err(|e| crate::invalid_input(format!("正则不合法：{e}")))?;

    let mut matches = Vec::new();
    let mut has_more = false;
    for caps in regex.captures_iter(text) {
        if matches.len() == MAX_MATCHES {
            has_more = true;
            break;
        }
        let Some(whole) = caps.get(0) else {
            continue;
        };
        matches.push(RegexMatch {
            text: whole.as_str().to_string(),
            start: char_offset(text, whole.start()),
            end: char_offset(text, whole.end()),
            groups: (1..caps.len())
                .map(|index| caps.get(index).map(|m| m.as_str().to_string()))
                .collect(),
        });
    }

    Ok(RegexResult {
        pattern: pattern.to_string(),
        matches,
        has_more,
    })
}

/// 契约只给 `input`，约定 `{"pattern": "...", "text": "..."}` 的 JSON；解析失败 `1001`。
pub fn parse_request(input: &str) -> Result<(String, String)> {
    #[derive(serde::Deserialize)]
    struct Request {
        pattern: String,
        #[serde(default)]
        text: String,
    }

    let request: Request = serde_json::from_str(input).map_err(|e| {
        crate::invalid_input(format!(
            "input 必须是 {{\"pattern\": \"...\", \"text\": \"...\"}}：{e}"
        ))
    })?;
    Ok((request.pattern, request.text))
}

/// 字节偏移 → 字符偏移（`byte_at` 必须是字符边界）。
fn char_offset(text: &str, byte_at: usize) -> usize {
    text[..byte_at].chars().count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_chinese_offsets_are_char_indexes() {
        let result = run(r"\d+", "身高 175，体重 70").expect("正则合法");
        assert_eq!(result.matches.len(), 2);
        assert_eq!(result.matches[0].text, "175");
        assert_eq!(result.matches[0].start, 3, "「身高 」占 3 个字符");
        assert_eq!(result.matches[1].start, 10, "「体重 」也各占 1 字符");
        assert!(!result.has_more);
    }

    #[test]
    fn test_capture_groups_and_none() {
        let result = run(r"(\w+)@(\w+)(\.com)?", "a@b.com c@d").expect("正则合法");
        assert_eq!(result.matches.len(), 2);
        assert_eq!(result.matches[0].groups.len(), 3);
        assert_eq!(result.matches[0].groups[0].as_deref(), Some("a"));
        assert_eq!(result.matches[0].groups[2].as_deref(), Some(".com"));
        assert_eq!(result.matches[1].groups[2], None, "未参与的组必须是 None");
    }

    #[test]
    fn test_invalid_pattern_is_1001_with_position() {
        let err = run(r"(abc", "abc").unwrap_err();
        assert_eq!(err.code, 1001);
        assert!(err.message.contains("正则不合法"), "{}", err.message);
        assert!(
            err.message.contains("unclosed group"),
            "regex crate 的原始错误要保留：{}",
            err.message
        );
    }

    #[test]
    fn test_no_match_is_empty_not_error() {
        let result = run(r"z+", "abc").expect("正则合法");
        assert!(result.matches.is_empty());
        assert!(!result.has_more);
    }

    #[test]
    fn test_cap_reports_has_more() {
        let text = "a".repeat(MAX_MATCHES + 5);
        let result = run(r"a", &text).expect("正则合法");
        assert_eq!(result.matches.len(), MAX_MATCHES);
        assert!(result.has_more, "超出上限必须置 has_more");
    }
}
