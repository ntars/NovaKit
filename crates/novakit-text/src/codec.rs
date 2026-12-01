// SPDX-License-Identifier: Apache-2.0

//! `codec.rs`（T-M2-03）：UTF-8 / GBK / GB18030 / Big5 互转。
//!
//! 解码与编码都走 encoding_rs 的 `*_without_replacement` 系列；不可映射时返回 `1001`，
//! message 里带首个不可映射字节偏移。旧 `encode.rs` 的 `encode_to_gbk` 只是
//! `as_bytes()`、`decode_from_gbk` 按 UTF-8 解——两处都是假的，本模块取代它们。
//!
//! 未替换成 `String::from_utf8_lossy`：替换字符会把「转换失败」变成「静默乱码」，
//! 违反 R-NOVA-11（静默吞错）。

use encoding_rs::{BIG5, DecoderResult, Encoding, GB18030, GBK, UTF_8};
use serde::Serialize;

use crate::Result;

/// 支持的编码标签（契约 `text.codec` 只收一个 `input`，故编码集合固定为这四个）。
pub const LABELS: [&str; 4] = ["utf-8", "gbk", "gb18030", "big5"];

/// 探测顺序：UTF-8 最严格，先试；GB18030 是 GBK 的超集，次之；Big5 最后。
const CANDIDATES: [(&str, &Encoding); 4] = [
    ("utf-8", UTF_8),
    ("gb18030", GB18030),
    ("big5", BIG5),
    ("gbk", GBK),
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CodecVariant {
    pub encoding: String,
    pub bytes_hex: Option<String>,
    pub unmappable_at: Option<usize>,
    pub roundtrip_ok: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CodecResult {
    pub text: String,
    pub variants: Vec<CodecVariant>,
}

/// 标签 → 编码；未知标签 `1001`。
pub fn resolve(label: &str) -> Result<&'static Encoding> {
    match label.trim().to_ascii_lowercase().as_str() {
        "utf-8" | "utf8" => Ok(UTF_8),
        "gbk" => Ok(GBK),
        "gb18030" => Ok(GB18030),
        "big5" => Ok(BIG5),
        other => Err(crate::invalid_input(format!(
            "不支持的编码：{other}（支持 {}）",
            LABELS.join(" / ")
        ))),
    }
}

/// 严格解码：成功返回文本，失败 `1001` 并指出首个不可映射字节偏移。
pub fn decode(input: &[u8], label: &str) -> Result<String> {
    let encoding = resolve(label)?;
    decode_strict(encoding, input).map_err(|at| invalid_at(label, at, input))
}

/// 严格编码：目标编码无法表示某字符时 `1001` 并指出该字符的字节偏移。
///
/// encoding_rs 对不可映射字符会生成 `&#NNNN;` 数字实体且 `had_errors = false`，
/// 所以这里用「编码后严格解码回来是否等于原文」判定，而不是只看 `had_errors`。
pub fn encode(text: &str, label: &str) -> Result<Vec<u8>> {
    let encoding = resolve(label)?;
    let (bytes, _, had_errors) = encoding.encode(text);
    if !had_errors && decode_strict(encoding, &bytes).is_ok_and(|back| back == text) {
        return Ok(bytes.into_owned());
    }
    let at = first_mismatch(encoding, text);
    let ch = text[at..]
        .chars()
        .next()
        .map(|c| c.to_string())
        .unwrap_or_default();
    Err(crate::invalid_input(format!(
        "{label} 无法表示字符「{ch}」（字节偏移 {at}）"
    )))
}

/// 探测源编码：UTF-8 → GB18030 → Big5 → GBK，全失败按 GB18030 报（由调用方判错）。
#[must_use]
pub fn detect(input: &[u8]) -> &'static str {
    for (label, encoding) in CANDIDATES {
        if decode_strict(encoding, input).is_ok() {
            return label;
        }
    }
    "gb18030"
}

/// 四编码一次转出，逐条往返校验——`text_codec` 命令直接返回这个结构。
#[must_use]
pub fn variants(text: &str) -> CodecResult {
    let rows = CANDIDATES
        .iter()
        .map(|(label, encoding)| match encode_strict(encoding, text) {
            Ok(bytes) => CodecVariant {
                encoding: (*label).to_string(),
                bytes_hex: Some(to_hex(&bytes)),
                unmappable_at: None,
                roundtrip_ok: decode_strict(encoding, &bytes).is_ok_and(|back| back == text),
            },
            Err(at) => CodecVariant {
                encoding: (*label).to_string(),
                bytes_hex: None,
                unmappable_at: Some(at),
                roundtrip_ok: false,
            },
        })
        .collect();
    CodecResult {
        text: text.to_string(),
        variants: rows,
    }
}

fn decode_strict(encoding: &'static Encoding, bytes: &[u8]) -> std::result::Result<String, usize> {
    let mut decoder = encoding.new_decoder_without_bom_handling();
    let mut out = String::with_capacity(bytes.len() + 16);
    let mut at = 0;
    loop {
        if out.capacity() - out.len() < 32 {
            out.reserve(4096);
        }
        let (result, read) =
            decoder.decode_to_string_without_replacement(&bytes[at..], &mut out, true);
        match result {
            DecoderResult::InputEmpty => return Ok(out),
            // `read` 含坏字节本身，`Malformed(bad, _)` 的 first 是坏字节个数。
            DecoderResult::Malformed(bad, _) => return Err(at + read - usize::from(bad)),
            DecoderResult::OutputFull => at += read,
        }
    }
}

fn encode_strict(encoding: &'static Encoding, text: &str) -> std::result::Result<Vec<u8>, usize> {
    let (bytes, _, had_errors) = encoding.encode(text);
    if had_errors {
        return Err(first_mismatch(encoding, text));
    }
    if decode_strict(encoding, &bytes).is_ok_and(|back| back == text) {
        Ok(bytes.into_owned())
    } else {
        Err(first_mismatch(encoding, text))
    }
}

/// 首个「编进去、解出来不一致」的字符字节偏移；全部一致返回 `text.len()`。
fn first_mismatch(encoding: &'static Encoding, text: &str) -> usize {
    for (offset, ch) in text.char_indices() {
        let one = ch.to_string();
        let (bytes, _, _) = encoding.encode(&one);
        if !decode_strict(encoding, &bytes).is_ok_and(|back| back == one) {
            return offset;
        }
    }
    text.len()
}

fn invalid_at(label: &str, at: usize, input: &[u8]) -> novakit_core::error::NkError {
    let byte = input
        .get(at)
        .map_or_else(|| "末尾".to_string(), |b| format!("0x{b:02X}"));
    crate::invalid_input(format!("{label} 在字节偏移 {at} 处不可映射（{byte}）"))
}

fn to_hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut acc, b| {
            let _ = write!(acc, "{b:02x}");
            acc
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_utf8_roundtrip() {
        let bytes = encode("你好，NovaKit", "utf-8").expect("编码");
        assert_eq!(decode(&bytes, "utf-8").expect("解码"), "你好，NovaKit");
    }

    #[test]
    fn test_gbk_roundtrip_is_not_utf8_bytes() {
        let bytes = encode("测试", "gbk").expect("GBK 编码");
        assert_eq!(bytes.len(), 4, "GBK 每汉字 2 字节");
        assert_eq!(decode(&bytes, "gbk").expect("GBK 解码"), "测试");
    }

    #[test]
    fn test_gb18030_reads_gbk_bytes() {
        let gbk = encode("中文", "gbk").expect("GBK 编码");
        assert_eq!(decode(&gbk, "gb18030").expect("GB18030 解码"), "中文");
        assert_eq!(detect(&gbk), "gb18030");
    }

    #[test]
    fn test_big5_cannot_encode_simplified_is_1001() {
        let err = encode("测试", "big5").unwrap_err();
        assert_eq!(err.code, 1001);
        assert!(err.message.contains("字节偏移 0"), "{}", err.message);
        assert!(err.message.contains('测'), "{}", err.message);
    }

    #[test]
    fn test_invalid_gbk_byte_is_1001_with_offset() {
        let err = decode(&[0x41, 0x41, 0xff], "gbk").unwrap_err();
        assert_eq!(err.code, 1001);
        assert!(err.message.contains("字节偏移 2"), "{}", err.message);
        assert!(err.message.contains("0xFF"), "{}", err.message);
    }

    #[test]
    fn test_unknown_label_is_1001() {
        let err = resolve("euc-kr").unwrap_err();
        assert_eq!(err.code, 1001);
        assert!(err.message.contains("euc-kr"), "{}", err.message);
    }

    #[test]
    fn test_variants_four_rows_and_hex() {
        let result = variants("hello");
        assert_eq!(result.variants.len(), 4);
        for row in &result.variants {
            assert!(row.roundtrip_ok, "{} 应往返成功", row.encoding);
            assert!(
                row.bytes_hex.as_deref().is_some_and(|hex| hex.len() == 10),
                "{}",
                row.encoding
            );
        }
    }

    #[test]
    fn test_variants_reports_unmappable_row() {
        let result = variants("测试");
        let big5 = result
            .variants
            .iter()
            .find(|row| row.encoding == "big5")
            .expect("big5 行");
        assert!(!big5.roundtrip_ok);
        assert_eq!(big5.unmappable_at, Some(0));
        assert!(big5.bytes_hex.is_none());
    }
}
