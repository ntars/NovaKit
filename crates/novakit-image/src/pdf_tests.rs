// SPDX-License-Identifier: Apache-2.0

use super::*;

/// 手拼一份最小 PDF：Catalog + Pages + N 个 Page，`media_box` 由参数决定。
fn build_pdf(page_count: usize, media_box: Option<&str>, rotate: Option<i32>) -> Vec<u8> {
    let mut objects: Vec<String> = Vec::new();
    objects.push("<< /Type /Catalog /Pages 2 0 R >>".to_string());
    let kids: Vec<String> = (0..page_count)
        .map(|index| format!("{} 0 R", 3 + index))
        .collect();
    objects.push(format!(
        "<< /Type /Pages /Kids [{}] /Count {page_count} >>",
        kids.join(" ")
    ));
    for _ in 0..page_count {
        let mut body = String::from("<< /Type /Page /Parent 2 0 R");
        if let Some(box_text) = media_box {
            body.push_str(&format!(" /MediaBox {box_text}"));
        }
        if let Some(degrees) = rotate {
            body.push_str(&format!(" /Rotate {degrees}"));
        }
        body.push_str(" >>");
        objects.push(body);
    }

    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.push_str(&format!("{} 0 obj\n{body}\nendobj\n", index + 1));
    }
    let xref_at = out.len();
    out.push_str(&format!(
        "xref\n0 {}\n0000000000 65535 f \n",
        objects.len() + 1
    ));
    for offset in offsets {
        out.push_str(&format!("{offset:010} 00000 n \n"));
    }
    out.push_str(&format!(
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n",
        objects.len() + 1
    ));
    out.into_bytes()
}

fn read(path: &std::path::Path) -> Vec<u8> {
    std::fs::read(path).expect("读夹具")
}

fn label(path: &std::path::Path) -> String {
    path.display().to_string()
}

fn write_temp(name: &str, bytes: &[u8]) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join("novakit-pdf-tests");
    std::fs::create_dir_all(&dir).expect("建临时目录");
    let path = dir.join(name);
    std::fs::write(&path, bytes).expect("写夹具");
    path
}

#[test]
fn test_hundred_pages_are_counted_with_sizes() {
    let path = write_temp("hundred.pdf", &build_pdf(100, Some("[0 0 612 792]"), None));
    let info = inspect_bytes(read(&path), &label(&path)).expect("100 页 PDF 应能解析");

    assert_eq!(info.pages, 100, "页数必须精确");
    assert_eq!(info.page_sizes.len(), 100, "100 页不该被截断");
    assert!(!info.truncated);
    let first = &info.page_sizes[0];
    assert_eq!((first.width_pt, first.height_pt), (612.0, 792.0));
    assert_eq!(first.rotate, 0);
    assert_eq!(info.page_sizes[99].index, 99, "页号 0 基且连续");
    assert_eq!(info.renderer, "pdf-rs");
    assert!(!info.embedded_editor, "本工具不提供内嵌编辑器");
    assert!(info.bytes > 0);
}

#[test]
fn test_page_meta_is_capped_but_count_stays_exact() {
    let path = write_temp("many.pdf", &build_pdf(600, Some("[0 0 595 842]"), None));
    let info = inspect_bytes(read(&path), &label(&path)).expect("600 页在上限内");
    assert_eq!(info.pages, 600);
    assert_eq!(info.page_sizes.len() as u32, PAGE_META_LIMIT);
    assert!(info.truncated, "超限必须标出来，前端才知道要懒加载");
}

#[test]
fn test_missing_media_box_falls_back_to_a4() {
    let path = write_temp("nobox.pdf", &build_pdf(1, None, None));
    let info = inspect_bytes(read(&path), &label(&path)).expect("无 MediaBox 也要能看");
    assert_eq!(info.page_sizes[0].width_pt, A4_WIDTH_PT);
    assert_eq!(info.page_sizes[0].height_pt, A4_HEIGHT_PT);
}

#[test]
fn test_rotate_is_reported() {
    let path = write_temp(
        "rotated.pdf",
        &build_pdf(2, Some("[0 0 200 400]"), Some(90)),
    );
    let info = inspect_bytes(read(&path), &label(&path)).expect("带 /Rotate 的页要能读");
    assert_eq!(info.page_sizes[0].rotate, 90);
    assert_eq!(info.page_sizes[1].width_pt, 200.0);
}

#[test]
fn test_broken_file_is_1001_and_never_guessed() {
    let path = write_temp("broken.pdf", b"this is definitely not a pdf at all");
    let error = inspect_bytes(read(&path), &label(&path)).expect_err("垃圾字节不能当 PDF");
    assert_eq!(error.code, 1001);
    assert!(error.message.contains("无法解析 PDF"), "{}", error.message);
}

#[test]
fn test_missing_file_is_1003_and_goes_through_safe_fs() {
    use novakit_core::fs::safe_fs::RealFs;
    let home = std::env::temp_dir().join("novakit-pdf-tests");
    std::fs::create_dir_all(&home).expect("建目录");
    let fs = RealFs::new(
        home.clone(),
        home.join("tmp"),
        home.join("trash"),
        64 * 1024 * 1024,
    );
    let path = home.join("definitely-absent.pdf");
    let _ = std::fs::remove_file(&path);
    let error = inspect(&fs, &path).expect_err("不存在的文件必须报错");
    assert_eq!(error.code, 1003);
    assert!(error.message.contains("不存在"), "{}", error.message);
}
