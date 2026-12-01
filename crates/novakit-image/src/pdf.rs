// SPDX-License-Identifier: Apache-2.0

//! `pdf.rs`（T-M4-07）：PDF 分页元数据。
//!
//! 只做「看清这份 PDF 有几页、每页多大、要不要转」，**不做内嵌编辑器**——
//! 渲染交给系统 PDF 能力（前端 WebView），这里只给分页所需的骨架，
//! 前端据此做虚拟滚动：只挂可视区那几页，100 页也不会一次性铺出来。
//!
//! 用 `pdf-rs/pdf`（`pdf` crate 0.9）解析。加密文件直接判 1001，不猜密码。

use std::path::Path;

use novakit_core::fs::safe_fs::SafeFs;
use pdf::error::PdfError;
use pdf::file::FileOptions;
use pdf::object::Page;
use serde::Serialize;

use crate::{Result, invalid_input};

/// 单份 PDF 最多认这么多页；超出的按「太大」拒掉，免得前端被拖死。
pub const MAX_PAGES: u32 = 5_000;
/// 最多回报多少页的尺寸（前端做滚动占位够用，不必铺满 5000 页）。
pub const PAGE_META_LIMIT: u32 = 512;
/// 单份 PDF 的读取上限。
pub const MAX_PDF_BYTES: usize = 512 * 1024 * 1024;
/// 页面没有 `/MediaBox` 时的兜底尺寸（A4，单位 pt）。
pub const A4_WIDTH_PT: f32 = 595.0;
pub const A4_HEIGHT_PT: f32 = 842.0;

/// 单页的版式信息。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PageInfo {
    /// 0 基页号。
    pub index: u32,
    pub width_pt: f32,
    pub height_pt: f32,
    /// `/Rotate` 的度数（0 / 90 / 180 / 270）。
    pub rotate: i32,
}

/// 一份 PDF 的骨架。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PdfInfo {
    pub path: String,
    pub bytes: u64,
    /// 真实页数，永远完整。
    pub pages: u32,
    /// 前 `PAGE_META_LIMIT` 页的版式。
    pub page_sizes: Vec<PageInfo>,
    /// `page_sizes` 是否被截断。
    pub truncated: bool,
    /// 解析器标识，前端据此决定走系统渲染还是降级提示。
    pub renderer: &'static str,
    /// 恒为 false：本工具不提供内嵌编辑（手册 T-M4-07）。
    pub embedded_editor: bool,
}

/// 读一份 PDF 的分页骨架。所有字节都经文件闸门（R-NOVA-05）。
pub fn inspect(fs: &dyn SafeFs, path: &Path) -> Result<PdfInfo> {
    let data = fs.read_bytes(path, MAX_PDF_BYTES as u64)?;
    let label = path.display().to_string();
    inspect_bytes(data, &label)
}

/// 解析已读入内存的 PDF 字节。
pub fn inspect_bytes(data: Vec<u8>, label: &str) -> Result<PdfInfo> {
    let bytes = data.len() as u64;
    let file = FileOptions::cached()
        .load(data)
        .map_err(|error| explain(label, error))?;
    let pages = file.num_pages();
    if pages > MAX_PAGES {
        return Err(invalid_input(format!(
            "PDF 有 {pages} 页，超过单份上限 {MAX_PAGES} 页"
        )));
    }
    let mut page_sizes = Vec::new();
    for index in 0..pages.min(PAGE_META_LIMIT) {
        let page = file
            .get_page(index)
            .map_err(|error| explain(label, error))?;
        page_sizes.push(page_info(index, &page));
    }
    Ok(PdfInfo {
        path: label.to_string(),
        bytes,
        pages,
        truncated: pages > PAGE_META_LIMIT,
        page_sizes,
        renderer: "pdf-rs",
        embedded_editor: false,
    })
}

/// 把一页压成 `PageInfo`；尺寸取 `/MediaBox`，没有就取 `/CropBox`，再没有就 A4。
fn page_info(index: u32, page: &Page) -> PageInfo {
    let (width_pt, height_pt) =
        page.media_box
            .or(page.crop_box)
            .map_or((A4_WIDTH_PT, A4_HEIGHT_PT), |rect| {
                let width = (rect.right - rect.left).abs();
                let height = (rect.top - rect.bottom).abs();
                if width < 1.0 || height < 1.0 {
                    (A4_WIDTH_PT, A4_HEIGHT_PT)
                } else {
                    (width, height)
                }
            });
    PageInfo {
        index,
        width_pt,
        height_pt,
        rotate: page.rotate,
    }
}

/// 解析失败一律 1001；加密单独给一句话，不去猜密码。
fn explain(label: &str, error: PdfError) -> crate::NkError {
    if matches!(unwrap_shared(&error), PdfError::InvalidPassword) {
        return invalid_input(format!("PDF 已加密，需要密码才能查看：{label}"));
    }
    invalid_input(format!("无法解析 PDF {label}：{error}"))
}

/// `pdf` 会把底层错误包一层 `Shared`，拆一层再判。
fn unwrap_shared(error: &PdfError) -> &PdfError {
    match error {
        PdfError::Shared { source } => unwrap_shared(source),
        other => other,
    }
}

#[cfg(test)]
#[path = "pdf_tests.rs"]
mod tests;
