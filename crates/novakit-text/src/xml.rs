// SPDX-License-Identifier: Apache-2.0

//! `xml.rs`（T-M2-02）：XML 格式化——先切成「文本 / 标签」序列，再按深度重排。
//!
//! 旧实现 `input.replace("><", ">\n<")` 在三处破坏语义：
//! 1. 属性值里的 `>`：`<a b="x>y">` 被当成标签提前结束；
//! 2. CDATA 里的 `>`：`<![CDATA[a>b]]>` 被劈开；
//! 3. 文本节点里的 `><`：`<p>a><b</p>` 被插入换行。
//!
//! 本模块对标签原文（属性、注释、CDATA、`<?xml?>`）逐字保留，只调整标签之间的换行与缩进，
//! 因此 `tags(输入) == tags(输出)` 恒成立——测试用这条不变量兜底。
//!
//! **未引 `quick-xml`**：新增依赖要走 §7 审批；按 T-M2-02 的失败回退，改手写状态机。

use crate::Result;

const INDENT: &str = "  ";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Open,
    Close,
    SelfClose,
    Comment,
    Cdata,
    Decl,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Piece {
    Text(String),
    Tag(Kind, String),
}

/// 格式化：空输入 `1001`；其余总成功（不解析语义，只重排布局）。
pub fn format_xml(input: &str) -> Result<String> {
    if input.trim().is_empty() {
        return Err(crate::invalid_input("输入为空"));
    }
    Ok(render(&scan(input)))
}

fn scan(input: &str) -> Vec<Piece> {
    let chars: Vec<char> = input.chars().collect();
    let mut pieces = Vec::new();
    let mut at = 0;
    let mut text_from = 0;
    while at < chars.len() {
        if chars[at] != '<' {
            at += 1;
            continue;
        }
        if at > text_from {
            pieces.push(Piece::Text(chars[text_from..at].iter().collect()));
        }
        let (kind, end) = classify(&chars, at);
        pieces.push(Piece::Tag(kind, chars[at..end].iter().collect()));
        at = end;
        text_from = end;
    }
    if text_from < chars.len() {
        pieces.push(Piece::Text(chars[text_from..].iter().collect()));
    }
    pieces
}

/// 从 `<` 起判定种类，返回 `(种类, 结束下标（不含）)`。
fn classify(chars: &[char], start: usize) -> (Kind, usize) {
    if starts_with(chars, start, "<!--") {
        return (Kind::Comment, until(chars, start + 4, "-->"));
    }
    if starts_with(chars, start, "<![CDATA[") {
        return (Kind::Cdata, until(chars, start + 9, "]]>"));
    }
    if starts_with(chars, start, "<?") {
        return (Kind::Decl, until(chars, start + 2, "?>"));
    }
    if starts_with(chars, start, "<!") {
        return (Kind::Decl, until(chars, start, ">"));
    }

    let end = tag_end(chars, start);
    let raw: String = chars[start..end].iter().collect();
    let kind = if raw.starts_with("</") {
        Kind::Close
    } else if raw.ends_with("/>") {
        Kind::SelfClose
    } else {
        Kind::Open
    };
    (kind, end)
}

/// 普通标签的 `>` 位置：跳过单双引号内的 `>`。
fn tag_end(chars: &[char], start: usize) -> usize {
    let mut at = start + 1;
    let mut quote: Option<char> = None;
    while at < chars.len() {
        let c = chars[at];
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None if c == '"' || c == '\'' => quote = Some(c),
            None if c == '>' => return at + 1,
            None => {}
        }
        at += 1;
    }
    chars.len()
}

fn starts_with(chars: &[char], at: usize, needle: &str) -> bool {
    let target: Vec<char> = needle.chars().collect();
    chars.len() >= at + target.len() && chars[at..at + target.len()] == target[..]
}

/// 从 `from` 起找 `needle`，返回其后一位；找不到返回末尾。
fn until(chars: &[char], from: usize, needle: &str) -> usize {
    let target: Vec<char> = needle.chars().collect();
    let mut at = from;
    while at + target.len() <= chars.len() {
        if chars[at..at + target.len()] == target[..] {
            return at + target.len();
        }
        at += 1;
    }
    chars.len()
}

fn render(pieces: &[Piece]) -> String {
    let mut out = String::new();
    let mut depth = 0usize;
    for piece in pieces {
        match piece {
            Piece::Text(text) => {
                let trimmed = text.trim();
                if !trimmed.is_empty() {
                    push_line(&mut out, depth, trimmed);
                }
            }
            Piece::Tag(kind, raw) => {
                if *kind == Kind::Close {
                    depth = depth.saturating_sub(1);
                }
                push_line(&mut out, depth, raw);
                if *kind == Kind::Open {
                    depth += 1;
                }
            }
        }
    }
    if !out.is_empty() {
        out.push('\n');
    }
    out
}

fn push_line(out: &mut String, depth: usize, line: &str) {
    if !out.is_empty() {
        out.push('\n');
    }
    for _ in 0..depth {
        out.push_str(INDENT);
    }
    out.push_str(line);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 结构指纹：所有标签原文（含属性/CDATA/注释），顺序敏感、布局无关。
    fn tags(source: &str) -> Vec<String> {
        scan(source)
            .into_iter()
            .filter_map(|piece| match piece {
                Piece::Tag(_, raw) => Some(raw),
                Piece::Text(_) => None,
            })
            .collect()
    }

    #[test]
    fn test_attribute_with_gt_stays_one_tag() {
        let src = r#"<a b="x>y"><c/></a>"#;
        let out = format_xml(src).expect("格式化");
        assert_eq!(tags(src), tags(&out), "标签序列必须逐字一致：{out}");
        assert_eq!(tags(src).len(), 3);
        assert!(out.contains(r#"b="x>y""#), "{out}");
    }

    #[test]
    fn test_cdata_kept_verbatim() {
        let src = "<root><![CDATA[a>b]]></root>";
        let out = format_xml(src).expect("格式化");
        assert!(out.contains("<![CDATA[a>b]]>"), "{out}");
        assert_eq!(tags(src), tags(&out));
    }

    #[test]
    fn test_single_quoted_attribute_with_gt() {
        let src = "<a b='x>y'>t</a>";
        let out = format_xml(src).expect("格式化");
        assert!(out.contains("b='x>y'"), "{out}");
        assert_eq!(tags(src), tags(&out));
    }

    #[test]
    fn test_nested_indent_two_spaces() {
        let out = format_xml("<a><b><c/></b></a>").expect("格式化");
        assert_eq!(out, "<a>\n  <b>\n    <c/>\n  </b>\n</a>\n");
    }

    #[test]
    fn test_text_node_kept_on_own_line() {
        let out = format_xml("<a>hi</a>").expect("格式化");
        assert_eq!(out, "<a>\n  hi\n</a>\n");
    }

    #[test]
    fn test_comment_and_decl_preserved() {
        let src = r#"<?xml version="1.0"?><!-- 注释 --><a/>"#;
        let out = format_xml(src).expect("格式化");
        assert_eq!(tags(src), tags(&out));
    }

    #[test]
    fn test_empty_input_is_1001() {
        let err = format_xml("  \n").unwrap_err();
        assert_eq!(err.code, 1001);
        assert_eq!(err.message, "输入为空");
    }
}
