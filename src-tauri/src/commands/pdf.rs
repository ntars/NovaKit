// SPDX-License-Identifier: Apache-2.0

//! `cmd_pdf_view`（T-M4-07）。
//!
//! 只回分页骨架，不把 PDF 塞进编辑器——渲染交给系统 PDF 能力，
//! 前端拿 `page_sizes` 做虚拟滚动占位（100 页也只挂可视区那几页）。

use novakit_core::error::NkError;
use novakit_core::fs::safe_fs::{RealFs, SafeFs};
use novakit_image::pdf::{self, PdfInfo};
use std::path::Path;
use std::sync::Arc;
use tauri::State;

/// `cmd_pdf_view {path}`：读一份 PDF 的页数与每页版式。
#[tauri::command]
pub fn cmd_pdf_view(fs: State<'_, Arc<RealFs>>, path: String) -> Result<PdfInfo, NkError> {
    let gate: &dyn SafeFs = fs.inner().as_ref();
    pdf::inspect(gate, Path::new(&path))
}
