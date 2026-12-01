// SPDX-License-Identifier: Apache-2.0

use super::*;
use image::{Rgba, RgbaImage};

fn canvas() -> RgbaImage {
    RgbaImage::from_pixel(80, 60, Rgba([255, 255, 255, 255]))
}

fn text_heavy(image: &RgbaImage, x0: u32, y0: u32, x1: u32, y1: u32) -> u32 {
    let mut count = 0;
    for y in y0..y1 {
        for x in x0..x1 {
            if image.get_pixel(x, y).0 != [255, 255, 255, 255] {
                count += 1;
            }
        }
    }
    count
}

#[test]
fn test_rect_draws_border_only() {
    let mut image = canvas();
    let count = apply(
        &mut image,
        &[Annotation::Rect {
            x: 10,
            y: 10,
            width: 30,
            height: 20,
            color: [255, 0, 0, 255],
            thickness: 1,
        }],
    )
    .expect("矩形应能画");
    assert_eq!(count, 1);
    assert_eq!(image.get_pixel(10, 10).0, [255, 0, 0, 255], "左上角上色");
    assert_eq!(image.get_pixel(39, 29).0, [255, 0, 0, 255], "右下角上色");
    assert_eq!(
        image.get_pixel(20, 20).0,
        [255, 255, 255, 255],
        "内部保持原样"
    );
    assert_eq!(image.get_pixel(0, 0).0, [255, 255, 255, 255], "框外不动");
}

#[test]
fn test_arrow_marks_end_and_has_wing() {
    let mut image = canvas();
    apply(
        &mut image,
        &[Annotation::Arrow {
            from: [5, 5],
            to: [60, 40],
            color: [0, 0, 255, 255],
            thickness: 2,
        }],
    )
    .expect("箭头应能画");
    assert_eq!(image.get_pixel(5, 5).0, [0, 0, 255, 255]);
    assert_eq!(image.get_pixel(60, 40).0, [0, 0, 255, 255]);
    // 箭头末端上方应有翼，主干之外的必有点
    let wing = text_heavy(&image, 40, 20, 65, 45);
    assert!(wing > 60, "箭头应有翼，实得 {wing} 个上色像素");
}

#[test]
fn test_text_draws_glyph_pixels_and_scales() {
    let mut small = canvas();
    apply(
        &mut small,
        &[Annotation::Text {
            x: 2,
            y: 2,
            text: "A".into(),
            color: [0, 0, 0, 255],
            scale: 1,
        }],
    )
    .expect("文字应能画");
    let one = text_heavy(&small, 0, 0, 80, 60);

    let mut big = canvas();
    apply(
        &mut big,
        &[Annotation::Text {
            x: 2,
            y: 2,
            text: "A".into(),
            color: [0, 0, 0, 255],
            scale: 3,
        }],
    )
    .expect("文字应能画");
    let three = text_heavy(&big, 0, 0, 80, 60);
    assert!(one > 8, "字模应有笔迹，实得 {one}");
    assert_eq!(three, one * 9, "scale 3 的面积应是 scale 1 的 9 倍");
    // 同一行的第二个字符向右偏移
    let mut word = canvas();
    apply(
        &mut word,
        &[Annotation::Text {
            x: 2,
            y: 2,
            text: "HI".into(),
            color: [0, 0, 0, 255],
            scale: 1,
        }],
    )
    .expect("文字应能画");
    assert!(
        text_heavy(&word, 8, 0, 14, 10) > 0,
        "第二个字符应在 x=8 之后"
    );
}

#[test]
fn test_mosaic_flattens_region_to_average() {
    let mut image = RgbaImage::from_pixel(20, 20, Rgba([200, 100, 50, 255]));
    // 4×4 的 2×2 角刷黑，其余仍是底色 → 整块平均 = (0*4 + 200*12)/16 = 150
    for y in 0..2 {
        for x in 0..2 {
            image.put_pixel(x, y, Rgba([0, 0, 0, 255]));
        }
    }
    apply(
        &mut image,
        &[Annotation::Mosaic {
            x: 0,
            y: 0,
            width: 4,
            height: 4,
            block: 4,
        }],
    )
    .expect("马赛克应能画");
    let first = image.get_pixel(0, 0).0;
    assert_eq!(
        image.get_pixel(3, 3).0,
        first,
        "同一块内必须完全一致，否则等于没遮住"
    );
    assert_eq!(first, [150, 75, 37, 255], "块色应是区域平均色");
    assert_eq!(image.get_pixel(15, 15).0, [200, 100, 50, 255], "区外不动");

    // 未遮挡敏感信息的证据：原来那 4 个黑像素已经不可分辨
    assert!(image.get_pixel(0, 0).0 != [0, 0, 0, 255]);
}

#[test]
fn test_out_of_bounds_is_clipped_not_panicked() {
    let mut image = canvas();
    apply(
        &mut image,
        &[
            Annotation::Rect {
                x: -50,
                y: -50,
                width: 40,
                height: 40,
                color: [1, 2, 3, 255],
                thickness: 1,
            },
            Annotation::Arrow {
                from: [-10, -10],
                to: [500, 500],
                color: [1, 2, 3, 255],
                thickness: 2,
            },
            Annotation::Text {
                x: -5,
                y: 55,
                text: "OVERFLOW".into(),
                color: [1, 2, 3, 255],
                scale: 2,
            },
            Annotation::Mosaic {
                x: 70,
                y: 50,
                width: 100,
                height: 100,
                block: 8,
            },
        ],
    )
    .expect("越界标注应被裁剪");
    assert_eq!(image.width(), 80);
}

#[test]
fn test_invalid_parameters_are_1001_and_image_untouched() {
    let cases = [
        Annotation::Rect {
            x: 0,
            y: 0,
            width: 10,
            height: 10,
            color: [255, 0, 0, 255],
            thickness: 0,
        },
        Annotation::Arrow {
            from: [0, 0],
            to: [5, 5],
            color: [255, 0, 0, 255],
            thickness: 99,
        },
        Annotation::Text {
            x: 0,
            y: 0,
            text: "OK".into(),
            color: [0, 0, 0, 255],
            scale: 0,
        },
        Annotation::Text {
            x: 0,
            y: 0,
            text: "x".repeat(MAX_TEXT_CHARS + 1),
            color: [0, 0, 0, 255],
            scale: 1,
        },
        Annotation::Mosaic {
            x: 0,
            y: 0,
            width: 10,
            height: 10,
            block: 0,
        },
    ];
    for case in cases {
        let mut image = canvas();
        let err = apply(&mut image, std::slice::from_ref(&case)).expect_err("非法参数必须报错");
        assert_eq!(err.code, 1001, "{case:?}");
        assert_eq!(
            image.get_pixel(0, 0).0,
            [255, 255, 255, 255],
            "自检失败时不许画一半：{case:?}"
        );
    }
}

#[test]
fn test_serde_roundtrip_and_defaults() {
    let json = r#"[
            {"kind":"rect","x":1,"y":2,"width":3,"height":4},
            {"kind":"arrow","from":[0,0],"to":[9,9]},
            {"kind":"text","x":5,"y":5,"text":"hi"},
            {"kind":"mosaic","x":0,"y":0,"width":8,"height":8}
        ]"#;
    let items: Vec<Annotation> = serde_json::from_str(json).expect("应能解析");
    assert_eq!(items.len(), 4);
    assert_eq!(items[0].kind(), "rect");
    let kinds: Vec<&str> = items.iter().map(Annotation::kind).collect();
    assert_eq!(kinds, ["rect", "arrow", "text", "mosaic"]);
    let back = serde_json::to_string(&items).expect("应能序列化");
    assert!(back.contains("\"kind\":\"text\""));
}
