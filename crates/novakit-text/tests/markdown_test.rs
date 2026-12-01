// SPDX-License-Identifier: Apache-2.0

//! T-M2-06 验收：Markdown 渲染的 XSS 三个用例 + 基本块/inline 能力。

use novakit_text::markdown::{Block, Inline, MarkdownDocument, render};

fn spans_of(doc: &MarkdownDocument) -> Vec<Inline> {
    match doc.blocks.first() {
        Some(Block::Paragraph { spans }) => spans.clone(),
        other => panic!("首块应是段落，实际：{other:?}"),
    }
}

fn as_json(doc: &MarkdownDocument) -> String {
    serde_json::to_string(doc).expect("文档可序列化")
}

/// 用例一：`javascript:` 链接必须降级成纯文本，不能变成可点击链接。
#[test]
fn markdown_javascript_link_is_downgraded_to_text() {
    let doc = render("[点我](javascript:alert(1))");
    let spans = spans_of(&doc);
    assert!(
        spans
            .iter()
            .all(|span| !matches!(span, Inline::Link { .. })),
        "不许产出 Link：{spans:?}"
    );
    assert_eq!(doc.blocks.len(), 1);
    assert!(
        doc.plain_text.contains("javascript:alert(1)"),
        "{}",
        doc.plain_text
    );
}

/// 用例二：`<script>` 只能是文本，序列化里不许出现任何 html 类节点。
#[test]
fn markdown_script_tag_stays_text() {
    let doc = render("<script>alert(1)</script>");
    assert_eq!(doc.blocks.len(), 1);
    assert_eq!(doc.plain_text, "<script>alert(1)</script>");
    let json = as_json(&doc);
    assert!(!json.contains("\"html\""), "不许出现 html 变体：{json}");
    assert!(!json.contains("innerHTML"));
}

/// 用例三：`<img onerror=...>` 只能是文本，不许产出 Image 节点。
#[test]
fn markdown_onerror_attribute_stays_text() {
    let doc = render("<img src=x onerror=alert(1)>");
    let spans = spans_of(&doc);
    assert!(
        spans
            .iter()
            .all(|span| !matches!(span, Inline::Image { .. })),
        "不许产出 Image：{spans:?}"
    );
    assert_eq!(doc.plain_text, "<img src=x onerror=alert(1)>");
}

#[test]
fn markdown_javascript_image_source_is_downgraded() {
    let doc = render("![图](javascript:alert(1))");
    let spans = spans_of(&doc);
    assert!(
        spans
            .iter()
            .all(|span| !matches!(span, Inline::Image { .. })),
        "不许产出 Image：{spans:?}"
    );
}

#[test]
fn markdown_safe_links_and_images_pass() {
    let doc = render("[站点](https://example.com/a?b=1) 与 ![图](https://example.com/i.png)");
    let spans = spans_of(&doc);
    assert!(spans.iter().any(|span| matches!(
        span,
        Inline::Link { href, .. } if href == "https://example.com/a?b=1"
    )));
    assert!(spans.iter().any(|span| matches!(
        span,
        Inline::Image { src, .. } if src == "https://example.com/i.png"
    )));
}

#[test]
fn markdown_scheme_obfuscation_is_rejected() {
    for source in [
        "[x](java\tscript:alert(1))",
        "[x](JavaScript:alert(1))",
        "[x](data:text/html;base64,PHNjcmlwdD4=)",
        "[x](vbscript:msgbox(1))",
        "[x](//evil.example/x)",
    ] {
        let doc = render(source);
        let spans = spans_of(&doc);
        assert!(
            spans
                .iter()
                .all(|span| !matches!(span, Inline::Link { .. })),
            "{source} 不该产出 Link：{spans:?}"
        );
    }
}

#[test]
fn markdown_relative_link_is_allowed() {
    let doc = render("[本页](#section)");
    assert!(matches!(
        spans_of(&doc).first(),
        Some(Inline::Link { href, .. }) if href == "#section"
    ));
}

#[test]
fn markdown_block_kinds() {
    let source = "# 标题\n\n```rust\nfn main() {}\n```\n\n- 甲\n- 乙\n\n1. 一\n\n> 引用\n\n---";
    let doc = render(source);
    assert!(matches!(
        doc.blocks.first(),
        Some(Block::Heading { level: 1, .. })
    ));
    assert!(doc.blocks.iter().any(
        |block| matches!(block, Block::CodeBlock { lang: Some(lang), code } if lang == "rust" && code.contains("fn main"))
    ));
    assert!(doc.blocks.iter().any(|block| matches!(
        block,
        Block::List { ordered: false, items } if items.len() == 2
    )));
    assert!(doc.blocks.iter().any(|block| matches!(
        block,
        Block::List { ordered: true, items } if items.len() == 1
    )));
    assert!(
        doc.blocks
            .iter()
            .any(|block| matches!(block, Block::Quote { .. }))
    );
    assert!(doc.blocks.iter().any(|block| matches!(block, Block::Rule)));
}

#[test]
fn markdown_inline_emphasis_and_code() {
    let doc = render("**粗** 与 *斜* 与 `码`");
    let spans = spans_of(&doc);
    assert!(
        spans
            .iter()
            .any(|span| matches!(span, Inline::Strong { text } if text == "粗"))
    );
    assert!(
        spans
            .iter()
            .any(|span| matches!(span, Inline::Emphasis { text } if text == "斜"))
    );
    assert!(
        spans
            .iter()
            .any(|span| matches!(span, Inline::Code { text } if text == "码"))
    );
}
