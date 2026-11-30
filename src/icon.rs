//! Turning an app's icon into pixels for a texture.
//!
//! sips hands us a PNG; this makes it into straight 8-bit RGBA bytes that egui
//! can wrap in a `ColorImage`, whatever colour layout or bit depth the PNG
//! happened to use.

/// Decode a PNG into (width, height, straight 8-bit RGBA bytes).
pub fn decode_png_rgba(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let mut decoder = png::Decoder::new(bytes);
    // Expand paletted / sub-8-bit images and strip 16-bit channels to 8-bit
    // so downstream RGBA indexing and egui ColorImage sizing never panic.
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder
        .read_info()
        .map_err(|e| format!("图标无法解码: {e}"))?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|e| format!("{e}"))?;
    let raw = &buf[..info.buffer_size()];
    let (w, h) = (info.width, info.height);
    let expected = (w as usize)
        .checked_mul(h as usize)
        .and_then(|n| n.checked_mul(4))
        .ok_or_else(|| "图标尺寸溢出".to_string())?;
    let rgba = match info.color_type {
        png::ColorType::Rgba => raw.to_vec(),
        png::ColorType::Rgb => raw
            .chunks_exact(3)
            .flat_map(|c| [c[0], c[1], c[2], 255])
            .collect(),
        png::ColorType::Grayscale => raw.iter().copied().flat_map(|g| [g, g, g, 255]).collect(),
        png::ColorType::GrayscaleAlpha => raw
            .chunks_exact(2)
            .flat_map(|c| [c[0], c[0], c[0], c[1]])
            .collect(),
        other => return Err(format!("不支持的图标颜色布局: {other:?}")),
    };
    if rgba.len() != expected {
        return Err("图标像素缓冲长度与尺寸不匹配".to_string());
    }
    Ok((w, h, rgba))
}

/// Some apps ship their icon on an opaque white canvas rather than on
/// transparent padding. Stretched into a tile, that white square shows as a
/// white card behind the artwork. Everything white that is reachable from
/// the icon's border is cleared to transparent, which removes the canvas
/// and leaves the artwork on nothing.
pub fn clear_white_plate(width: u32, height: u32, rgba: &mut [u8]) {
    let w = width as usize;
    let h = height as usize;
    if w == 0 || h == 0 || rgba.len() < w.saturating_mul(h).saturating_mul(4) {
        return;
    }
    let mut stack: Vec<(usize, usize)> = Vec::new();
    for x in 0..w {
        for y in [0, h - 1] {
            if white_at(rgba, y * w + x) {
                stack.push((x, y));
            }
        }
    }
    for y in 0..h {
        for x in [0, w - 1] {
            if white_at(rgba, y * w + x) {
                stack.push((x, y));
            }
        }
    }
    while let Some((x, y)) = stack.pop() {
        let i = y * w + x;
        if !white_at(rgba, i) {
            continue;
        }
        rgba[i * 4 + 3] = 0;
        if x > 0 {
            stack.push((x - 1, y));
        }
        if x + 1 < w {
            stack.push((x + 1, y));
        }
        if y > 0 {
            stack.push((x, y - 1));
        }
        if y + 1 < h {
            stack.push((x, y + 1));
        }
    }
}

fn white_at(rgba: &[u8], i: usize) -> bool {
    let p = &rgba[i * 4..i * 4 + 4];
    p[3] > 200 && p[0] > 232 && p[1] > 232 && p[2] > 232
}

/// The part of a decoded icon that actually carries artwork, as texture
/// coordinates (u0, v0, u1, v1). A Mac icon is a rounded square floating
/// inside transparent padding; stretching just this part makes the
/// artwork fill the whole tile instead of sitting small in the middle.
pub fn artwork_uv(width: u32, height: u32, rgba: &[u8]) -> (f32, f32, f32, f32) {
    let w = width as usize;
    let h = height as usize;
    if w == 0 || h == 0 || rgba.len() < w.saturating_mul(h).saturating_mul(4) {
        return (0.0, 0.0, 1.0, 1.0);
    }
    let (mut x0, mut y0, mut x1, mut y1) = (width, height, 0u32, 0u32);
    let mut seen = false;
    for y in 0..height {
        for x in 0..width {
            let alpha = rgba[(y as usize * w + x as usize) * 4 + 3];
            if alpha > 16 {
                seen = true;
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x + 1);
                y1 = y1.max(y + 1);
            }
        }
    }
    if !seen {
        return (0.0, 0.0, 1.0, 1.0);
    }
    let as_uv = |v: u32, m: u32| v as f32 / m as f32;
    (
        as_uv(x0, width),
        as_uv(y0, height),
        as_uv(x1, width),
        as_uv(y1, height),
    )
}
