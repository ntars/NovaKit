// SPDX-License-Identifier: Apache-2.0

//! `markdown.rs`（T-M2-06）：Markdown → 渲染指令（**不是 HTML 字符串**）。
//!
//! 三条硬约束：
//! 1. 绝不产出 HTML：`Block` / `Inline` 里没有 `Html` 变体，前端只能用文本节点渲染；
//! 2. 不用正则过滤 HTML：`<` 一律当普通字符，`<script>` 只是文本；
//! 3. 链接与图片地址过白名单，`javascript:` / `data:` / `vbscript:` 降级为纯文本。
//!
//! 简化（后续卡可补）：不合并连续行成段、不支持嵌套列表、不支持引用内多行。

use serde::Serialize;

/// 允许出现在 `href` / `src` 的 scheme。
const ALLOWED_SCHEMES: [&str; 4] = ["http", "https", "mailto", "ftp"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Inline {
    Text { text: String },
    Strong { text: String },
    Emphasis { text: String },
    Code { text: String },
    Link { text: String, href: String },
    Image { alt: String, src: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Block {
    Heading {
        level: u8,
        spans: Vec<Inline>,
    },
    Paragraph {
        spans: Vec<Inline>,
    },
    CodeBlock {
        lang: Option<String>,
        code: String,
    },
    Quote {
        spans: Vec<Inline>,
    },
    List {
        ordered: bool,
        items: Vec<Vec<Inline>>,
    },
    Rule,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MarkdownDocument {
    pub blocks: Vec<Block>,
    /// 去掉标记的纯文本，供搜索与导出。
    pub plain_text: String,
}

pub fn render(source: &str) -> MarkdownDocument {
    let mut blocks = Vec::new();
    let mut lines = source.lines().peekable();

    while let Some(line) = lines.next() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with("```") {
            blocks.push(code_block(&mut lines, trimmed));
            continue;
        }
        if let Some(level) = heading_level(trimmed) {
            let body = trimmed[usize::from(level)..].trim_start();
            blocks.push(Block::Heading {
                level,
                spans: inline_spans(body),
            });
            continue;
        }
        if is_rule(trimmed) {
            blocks.push(Block::Rule);
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix('>') {
            blocks.push(Block::Quote {
                spans: inline_spans(rest.trim_start()),
            });
            continue;
        }
        if let Some(ordered) = list_marker(trimmed) {
            blocks.push(list_block(&mut lines, trimmed, ordered));
            continue;
        }
        blocks.push(Block::Paragraph {
            spans: inline_spans(trimmed),
        });
    }

    let plain_text = blocks
        .iter()
        .map(plain_of)
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join("\n");

    MarkdownDocument { blocks, plain_text }
}

fn code_block(lines: &mut std::iter::Peekable<std::str::Lines<'_>>, fence: &str) -> Block {
    let lang = fence.trim_start_matches('`').trim();
    let mut code = String::new();
    for body in lines.by_ref() {
        if body.trim_start().starts_with("```") {
            break;
        }
        code.push_str(body);
        code.push('\n');
    }
    Block::CodeBlock {
        lang: if lang.is_empty() {
            None
        } else {
            Some(lang.to_string())
        },
        code,
    }
}

fn list_block(
    lines: &mut std::iter::Peekable<std::str::Lines<'_>>,
    first: &str,
    ordered: bool,
) -> Block {
    let mut items = vec![list_item(first, ordered)];
    while let Some(next) = lines.peek() {
        let trimmed = next.trim();
        if trimmed.is_empty() || list_marker(trimmed) != Some(ordered) {
            break;
        }
        let line = lines.next().unwrap_or_default();
        items.push(list_item(line.trim(), ordered));
    }
    Block::List { ordered, items }
}

fn heading_level(line: &str) -> Option<u8> {
    let level = line.chars().take_while(|c| *c == '#').count();
    if (1..=6).contains(&level) && line.chars().nth(level) == Some(' ') {
        Some(u8::try_from(level).unwrap_or(6))
    } else {
        None
    }
}

fn is_rule(line: &str) -> bool {
    let compact: String = line.chars().filter(|c| !c.is_whitespace()).collect();
    compact.len() >= 3
        && (compact.chars().all(|c| c == '-')
            || compact.chars().all(|c| c == '*')
            || compact.chars().all(|c| c == '_'))
}

fn list_marker(line: &str) -> Option<bool> {
    if line.starts_with("- ") || line.starts_with("* ") || line.starts_with("+ ") {
        return Some(false);
    }
    let digits = line.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits > 0 && line[digits..].starts_with(". ") {
        Some(true)
    } else {
        None
    }
}

fn list_item(line: &str, ordered: bool) -> Vec<Inline> {
    let stripped = if ordered {
        let digits = line.chars().take_while(|c| c.is_ascii_digit()).count();
        line[digits..].trim_start_matches('.').trim_start()
    } else {
        line.trim_start_matches(['-', '*', '+']).trim_start()
    };
    inline_spans(stripped)
}

fn inline_spans(text: &str) -> Vec<Inline> {
    let chars: Vec<char> = text.chars().collect();
    let mut spans: Vec<Inline> = Vec::new();
    let mut buffer = String::new();
    let mut index = 0;

    while index < chars.len() {
        if let Some((span, next)) = try_inline(&chars, index) {
            push_buffer(&mut spans, &mut buffer);
            spans.push(span);
            index = next;
        } else {
            if let Some(here) = chars.get(index) {
                buffer.push(*here);
            }
            index += 1;
        }
    }
    push_buffer(&mut spans, &mut buffer);
    spans
}

fn try_inline(chars: &[char], at: usize) -> Option<(Inline, usize)> {
    match *chars.get(at)? {
        '`' => {
            let end = find_seq(chars, at + 1, "`")?;
            Some((
                Inline::Code {
                    text: collect(chars, at + 1, end),
                },
                end + 1,
            ))
        }
        '!' if chars.get(at + 1) == Some(&'[') => {
            let (label, target, next) = parse_link(chars, at + 1)?;
            Some((image_or_text(&label, &target), next))
        }
        '[' => {
            let (label, target, next) = parse_link(chars, at)?;
            Some((link_or_text(&label, &target), next))
        }
        '*' => {
            let doubled = chars.get(at + 1) == Some(&'*');
            let mark = if doubled { "**" } else { "*" };
            let end = find_seq(chars, at + mark.len(), mark)?;
            let text = collect(chars, at + mark.len(), end);
            if text.is_empty() {
                return None;
            }
            let span = if doubled {
                Inline::Strong { text }
            } else {
                Inline::Emphasis { text }
            };
            Some((span, end + mark.len()))
        }
        _ => None,
    }
}

fn parse_link(chars: &[char], at: usize) -> Option<(String, String, usize)> {
    if chars.get(at) != Some(&'[') {
        return None;
    }
    let close = find_seq(chars, at + 1, "]")?;
    if chars.get(close + 1) != Some(&'(') {
        return None;
    }
    let end = find_seq(chars, close + 2, ")")?;
    Some((
        collect(chars, at + 1, close),
        collect(chars, close + 2, end),
        end + 1,
    ))
}

fn image_or_text(alt: &str, target: &str) -> Inline {
    match safe_url(target) {
        Some(src) => Inline::Image {
            alt: alt.to_string(),
            src,
        },
        None => Inline::Text {
            text: format!("![{alt}]({target})"),
        },
    }
}

fn link_or_text(label: &str, target: &str) -> Inline {
    match safe_url(target) {
        Some(href) => Inline::Link {
            text: label.to_string(),
            href,
        },
        None => Inline::Text {
            text: format!("[{label}]({target})"),
        },
    }
}

/// 地址白名单：`javascript:` / `data:` / `vbscript:` 之类一律 `None`。
/// 去掉控制字符与空白后再判 scheme，防 `java\tscript:` 绕过。
fn safe_url(raw: &str) -> Option<String> {
    let cleaned: String = raw
        .chars()
        .filter(|c| !c.is_control() && !c.is_whitespace())
        .collect();
    if cleaned.is_empty() || cleaned.starts_with("//") {
        return None;
    }
    let lower = cleaned.to_ascii_lowercase();
    let Some(colon) = lower.find(':') else {
        return Some(cleaned);
    };
    let scheme = &lower[..colon];
    let scheme_like = scheme
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    if !scheme_like {
        // 不是 scheme 字面（`./a:b`、`#x` 等相对路径）→ 放行
        return Some(cleaned);
    }
    if ALLOWED_SCHEMES.contains(&scheme) {
        Some(cleaned)
    } else {
        None
    }
}

fn collect(chars: &[char], from: usize, to: usize) -> String {
    chars
        .get(from..to)
        .map(|slice| slice.iter().collect())
        .unwrap_or_default()
}

fn find_seq(chars: &[char], from: usize, needle: &str) -> Option<usize> {
    let needle: Vec<char> = needle.chars().collect();
    if needle.is_empty() || from + needle.len() > chars.len() {
        return None;
    }
    (from..=chars.len() - needle.len())
        .find(|&index| chars.get(index..index + needle.len()) == Some(needle.as_slice()))
}

fn push_buffer(spans: &mut Vec<Inline>, buffer: &mut String) {
    if !buffer.is_empty() {
        spans.push(Inline::Text {
            text: std::mem::take(buffer),
        });
    }
}

fn plain_of(block: &Block) -> String {
    match block {
        Block::Heading { spans, .. } | Block::Paragraph { spans } | Block::Quote { spans } => {
            spans_text(spans)
        }
        Block::CodeBlock { code, .. } => code.trim_end().to_string(),
        Block::List { items, .. } => items
            .iter()
            .map(|spans| spans_text(spans))
            .collect::<Vec<_>>()
            .join("\n"),
        Block::Rule => String::new(),
    }
}

fn spans_text(spans: &[Inline]) -> String {
    spans
        .iter()
        .map(|span| match span {
            Inline::Text { text }
            | Inline::Strong { text }
            | Inline::Emphasis { text }
            | Inline::Code { text }
            | Inline::Link { text, .. } => text.clone(),
            Inline::Image { alt, .. } => alt.clone(),
        })
        .collect()
}
