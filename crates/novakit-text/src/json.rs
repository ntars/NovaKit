// SPDX-License-Identifier: Apache-2.0

//! `text.json`（T-M2-01）：一次解析，四种输出 —— 2 空格 / 4 空格 / 制表符 / 压缩。
//!
//! 为什么一次给四种：契约 `text_json` 只有 `input` 一个参数（`contracts/ipc.json:42`），
//! 缩进由前端挑，避免同一份输入解析四遍。
//!
//! 失败一律 `1001 INVALID_INPUT`，message 带行列（凭证要求含 `line`）。

use crate::Result;
use serde::Serialize;
use serde_json::ser::PrettyFormatter;
use serde_json::{Error as ParseError, Value};

/// 两空格缩进（多数编辑器默认）。
pub const INDENT_TWO: &[u8] = b"  ";
/// 四空格缩进。
pub const INDENT_FOUR: &[u8] = b"    ";
/// 制表符缩进。
pub const INDENT_TAB: &[u8] = b"\t";

/// 契约 `JsonResult`：四种形态同时返回。`ok` 恒为真（坏输入走 `Err(1001)`）。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct JsonResult {
    pub ok: bool,
    pub formatted_2: String,
    pub formatted_4: String,
    pub formatted_tab: String,
    pub minified: String,
}

/// 解析 + 渲染四种形态。
pub fn analyze(input: &str) -> Result<JsonResult> {
    if input.trim().is_empty() {
        return Err(crate::invalid_input("输入为空"));
    }

    let value: Value =
        serde_json::from_str(input).map_err(|e| crate::invalid_input(describe(&e)))?;

    Ok(JsonResult {
        ok: true,
        formatted_2: render(&value, INDENT_TWO)?,
        formatted_4: render(&value, INDENT_FOUR)?,
        formatted_tab: render(&value, INDENT_TAB)?,
        minified: serde_json::to_string(&value)
            .map_err(|e| crate::invalid_input(format!("JSON 压缩失败：{e}")))?,
    })
}

/// 按指定缩进序列化；`Value` 不会再失败，这里的错误只可能是编码问题。
fn render(value: &Value, indent: &[u8]) -> Result<String> {
    let mut buffer = Vec::new();
    let formatter = PrettyFormatter::with_indent(indent);
    let mut serializer = serde_json::Serializer::with_formatter(&mut buffer, formatter);
    value
        .serialize(&mut serializer)
        .map_err(|e| crate::invalid_input(format!("JSON 序列化失败：{e}")))?;
    String::from_utf8(buffer).map_err(|e| crate::invalid_input(format!("输出不是合法 UTF-8：{e}")))
}

/// 把 serde_json 的错误翻成「第 X 行第 Y 列（line X, column Y）」。
fn describe(err: &ParseError) -> String {
    format!(
        "JSON 解析失败：第 {} 行第 {} 列（line {}, column {}）：{}",
        err.line(),
        err.column(),
        err.line(),
        err.column(),
        err
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{"name":"诺瓦","tags":[1,2,{"deep":true}],"n":null}"#;

    #[test]
    fn test_four_forms_keep_semantics() {
        let out = analyze(SAMPLE).expect("合法 JSON");
        assert!(out.ok);
        assert!(out.formatted_2.contains("\n  \"name\""));
        assert!(out.formatted_4.contains("\n    \"name\""));
        assert!(out.formatted_tab.contains("\n\t\"name\""));
        assert!(!out.minified.contains('\n'));

        let original: Value = serde_json::from_str(SAMPLE).expect("原样可解析");
        for text in [
            &out.formatted_2,
            &out.formatted_4,
            &out.formatted_tab,
            &out.minified,
        ] {
            let parsed: Value = serde_json::from_str(text).expect("输出可再解析");
            assert_eq!(parsed, original, "格式化后语义必须不变：{text}");
        }
    }

    #[test]
    fn test_invalid_json_is_1001_with_line_and_column() {
        let err = analyze("{\n  \"a\": 1,\n  \"b\":\n}").unwrap_err();
        assert_eq!(err.code, 1001);
        assert_eq!(err.name, "INVALID_INPUT");
        assert!(
            err.message.contains("line"),
            "message 必须含 line：{}",
            err.message
        );
        assert!(err.message.contains('行'), "{}", err.message);
        assert!(err.message.contains('列'), "{}", err.message);
    }

    #[test]
    fn test_empty_input_is_1001() {
        let err = analyze("   \n\t").unwrap_err();
        assert_eq!(err.code, 1001);
        assert_eq!(err.message, "输入为空");
    }

    #[test]
    fn test_unicode_is_not_escaped() {
        let out = analyze(r#"{"k":"中文"}"#).expect("合法 JSON");
        assert!(out.formatted_2.contains("中文"), "{}", out.formatted_2);
    }
}
