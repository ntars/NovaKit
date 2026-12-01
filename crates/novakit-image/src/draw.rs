// SPDX-License-Identifier: Apache-2.0

//! `draw.rs`：标注用的光栅化原语（点、笔刷、线、框、箭头、点阵文字、马赛克）。
//!
//! 拆出来是因为 `annotate.rs` 只该管「标注是什么、参数合不合法」，画像素的脏活放这里。
//! 全部越界裁剪、全部不 panic。

use image::{Rgba, RgbaImage};

use crate::font;

/// 一个像素，越界丢弃。
pub(crate) fn set_pixel(image: &mut RgbaImage, x: i64, y: i64, color: [u8; 4]) {
    if x < 0 || y < 0 {
        return;
    }
    let (Ok(px), Ok(py)) = (u32::try_from(x), u32::try_from(y)) else {
        return;
    };
    if px < image.width() && py < image.height() {
        image.put_pixel(px, py, Rgba(color));
    }
}

/// 以点为中心盖一个 `thickness × thickness` 的方笔刷。
pub(crate) fn brush(image: &mut RgbaImage, x: i64, y: i64, color: [u8; 4], thickness: u32) {
    let half = i64::from(thickness / 2);
    for dy in -half..=half {
        for dx in -half..=half {
            set_pixel(image, x + dx, y + dy, color);
        }
    }
}

/// Bresenham 直线。
pub(crate) fn line(
    image: &mut RgbaImage,
    from: [i32; 2],
    to: [i32; 2],
    color: [u8; 4],
    thickness: u32,
) {
    let (mut x, mut y) = (i64::from(from[0]), i64::from(from[1]));
    let (x1, y1) = (i64::from(to[0]), i64::from(to[1]));
    let dx = (x1 - x).abs();
    let dy = -(y1 - y).abs();
    let sx = if x < x1 { 1 } else { -1 };
    let sy = if y < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    loop {
        brush(image, x, y, color, thickness);
        if x == x1 && y == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
        }
    }
}

/// 空心矩形：四条边分别画线。
pub(crate) fn rect(
    image: &mut RgbaImage,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    color: [u8; 4],
    thickness: u32,
) {
    if width == 0 || height == 0 {
        return;
    }
    let right = x.saturating_add(i32::try_from(width.saturating_sub(1)).unwrap_or(i32::MAX));
    let bottom = y.saturating_add(i32::try_from(height.saturating_sub(1)).unwrap_or(i32::MAX));
    line(image, [x, y], [right, y], color, thickness);
    line(image, [x, bottom], [right, bottom], color, thickness);
    line(image, [x, y], [x, bottom], color, thickness);
    line(image, [right, y], [right, bottom], color, thickness);
}

/// 箭头：主干 + 两条翼。翼长随线宽与主干长度自适应，短箭头也不会糊成一团。
pub(crate) fn arrow(
    image: &mut RgbaImage,
    from: [i32; 2],
    to: [i32; 2],
    color: [u8; 4],
    thickness: u32,
) {
    line(image, from, to, color, thickness);
    let dx = f64::from(to[0] - from[0]);
    let dy = f64::from(to[1] - from[1]);
    let length = dx.hypot(dy);
    if length < 1.0 {
        return;
    }
    let (ux, uy) = (dx / length, dy / length);
    let wing = (length * 0.28).clamp(6.0, 48.0) + f64::from(thickness) * 2.0;
    let cos = 0.87_f64;
    let sin = 0.5_f64;
    for sign in [1.0_f64, -1.0_f64] {
        let rx = -(ux * cos - uy * sin * sign);
        let ry = -(ux * sin * sign + uy * cos);
        let tip = [
            to[0].saturating_add((rx * wing).round() as i32),
            to[1].saturating_add((ry * wing).round() as i32),
        ];
        line(image, to, tip, color, thickness);
    }
}

/// 点阵文字：每个字模位按 `scale × scale` 方块铺开。
pub(crate) fn text(image: &mut RgbaImage, x: i32, y: i32, text: &str, color: [u8; 4], scale: u32) {
    let step = (font::GLYPH_WIDTH + font::GLYPH_GAP) * scale;
    let mut origin_x = i64::from(x);
    for ch in text.chars() {
        let bitmap = font::glyph(ch);
        for (row, bits) in bitmap.iter().enumerate() {
            for col in 0..font::GLYPH_WIDTH {
                let mask = 1 << (font::GLYPH_WIDTH - 1 - col);
                if bits & mask == 0 {
                    continue;
                }
                fill_block(
                    image,
                    origin_x + i64::from(col * scale),
                    i64::from(y) + i64::from(row as u32 * scale),
                    scale,
                    color,
                );
            }
        }
        origin_x += i64::from(step);
    }
}

/// 填充一个 `size × size` 方块。
pub(crate) fn fill_block(image: &mut RgbaImage, x: i64, y: i64, size: u32, color: [u8; 4]) {
    for dy in 0..i64::from(size) {
        for dx in 0..i64::from(size) {
            set_pixel(image, x + dx, y + dy, color);
        }
    }
}

/// 区域马赛克：每块取平均色后整块填满。
pub(crate) fn mosaic(image: &mut RgbaImage, x: i32, y: i32, width: u32, height: u32, block: u32) {
    let Some((x0, y0, x1, y1)) = clip_region(image, x, y, width, height) else {
        return;
    };
    let step = block.max(1);
    let mut by = y0;
    while by < y1 {
        let mut bx = x0;
        while bx < x1 {
            let ex = (bx + step).min(x1);
            let ey = (by + step).min(y1);
            let average = average_region(image, bx, by, ex, ey);
            for py in by..ey {
                for px in bx..ex {
                    image.put_pixel(px, py, Rgba(average));
                }
            }
            bx = ex;
        }
        by = by.saturating_add(step);
        if step == 0 {
            break;
        }
    }
}

/// 把矩形裁到图内，返回 `(x0, y0, x1, y1)` 半开区间；完全在外则 `None`。
pub(crate) fn clip_region(
    image: &RgbaImage,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
) -> Option<(u32, u32, u32, u32)> {
    if width == 0 || height == 0 {
        return None;
    }
    let x1 = i64::from(x) + i64::from(width);
    let y1 = i64::from(y) + i64::from(height);
    let x0 = i64::from(x).max(0);
    let y0 = i64::from(y).max(0);
    let x1 = x1.min(i64::from(image.width()));
    let y1 = y1.min(i64::from(image.height()));
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    Some((
        u32::try_from(x0).ok()?,
        u32::try_from(y0).ok()?,
        u32::try_from(x1).ok()?,
        u32::try_from(y1).ok()?,
    ))
}

/// 区域内平均色（含 alpha 也平均）。
pub(crate) fn average_region(image: &RgbaImage, x0: u32, y0: u32, x1: u32, y1: u32) -> [u8; 4] {
    let mut sums = [0u64; 4];
    let mut count = 0u64;
    for y in y0..y1 {
        for x in x0..x1 {
            let pixel = image.get_pixel(x, y).0;
            for (index, channel) in pixel.iter().enumerate() {
                sums[index] += u64::from(*channel);
            }
            count += 1;
        }
    }
    if count == 0 {
        return [0, 0, 0, 0];
    }
    let mut out = [0u8; 4];
    for (index, sum) in sums.iter().enumerate() {
        out[index] = u8::try_from(sum / count).unwrap_or(255);
    }
    out
}
