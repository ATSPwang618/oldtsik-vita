//! SDL-compatible caption coverage composition. Only intersecting glyphs within
//! the same old caption surface are merged; different fallback runs stay layers.
use super::{atlas::CaptionKey, Atlas, PlacedGlyph};

/// Compose the coverage masks of one legacy caption, not the tinted output.
/// Only connected overlapping intervals are merged. Normal nonoverlapping
/// captions keep their existing glyph quads without an extra mask/upload.
pub(crate) fn caption_quads(
    atlas: &mut Atlas,
    glyphs: &[PlacedGlyph],
    preferred: u8,
    size: u16,
    outline: u8,
) -> Result<Vec<PlacedGlyph>, String> {
    let mut out = Vec::with_capacity(glyphs.len());
    let mut run = 0;
    while run < glyphs.len() {
        let face = glyphs[run].face;
        let mut end = run + 1;
        while end < glyphs.len() && face == preferred && glyphs[end].face == face {
            end += 1;
        }
        let mut ink: Vec<_> = glyphs[run..end]
            .iter()
            .copied()
            .filter(|g| g.slot.width > 0 && g.slot.height > 0)
            .collect();
        // OR composition is commutative within this single-colour/font surface;
        // disjoint components may be ordered by x without changing painter order.
        ink.sort_by_key(|g| g.x + g.slot.left);
        let mut first = 0;
        while first < ink.len() {
            let mut last = first + 1;
            let mut right = ink[first].x + ink[first].slot.left + ink[first].slot.width as i32;
            while last < ink.len() && ink[last].x + ink[last].slot.left < right {
                right = right.max(ink[last].x + ink[last].slot.left + ink[last].slot.width as i32);
                last += 1;
            }
            if last == first + 1 {
                out.push(ink[first]);
            } else {
                compose_cluster(atlas, &ink[first..last], size, outline, &mut out)?;
            }
            first = last;
        }
        run = end;
    }
    Ok(out)
}
fn compose_cluster(
    atlas: &mut Atlas,
    parts: &[PlacedGlyph],
    size: u16,
    outline: u8,
    out: &mut Vec<PlacedGlyph>,
) -> Result<(), String> {
    let left = parts.iter().map(|g| g.x + g.slot.left).min().unwrap();
    let right = parts
        .iter()
        .map(|g| g.x + g.slot.left + g.slot.width as i32)
        .max()
        .unwrap();
    let top = parts.iter().map(|g| -g.slot.top).min().unwrap();
    let bottom = parts
        .iter()
        .map(|g| -g.slot.top + g.slot.height as i32)
        .max()
        .unwrap();
    let width = (right - left) as u32;
    let height = (bottom - top) as u32;
    let tile = atlas.side() - 2;
    for yy in (0..height).step_by(tile as usize) {
        for xx in (0..width).step_by(tile as usize) {
            let w = tile.min(width - xx);
            let h = tile.min(height - yy);
            let key = CaptionKey {
                face: parts[0].face,
                size,
                outline,
                parts: parts.iter().map(|g| (g.ch, g.x - left)).collect(),
                tile: (xx, yy),
            };
            let slot = if let Some(slot) = atlas.caption(&key) {
                slot
            } else {
                // Bounded to one atlas tile, including a very long connected run.
                // Source masks stay immutable; only this new coverage bitmap uses OR.
                let mut alpha = vec![0u8; (w * h) as usize];
                let tx = left + xx as i32;
                let ty = top + yy as i32;
                for g in parts {
                    let gx = g.x + g.slot.left;
                    let gy = -g.slot.top;
                    let x0 = tx.max(gx);
                    let y0 = ty.max(gy);
                    let x1 = (tx + w as i32).min(gx + g.slot.width as i32);
                    let y1 = (ty + h as i32).min(gy + g.slot.height as i32);
                    for y in y0..y1 {
                        for x in x0..x1 {
                            let source = atlas
                                .alpha_pixel(
                                    g.slot.page,
                                    g.slot.x + (x - gx) as u32,
                                    g.slot.y + (y - gy) as u32,
                                )
                                .ok_or("Invalid caption source slot")?;
                            alpha[((y - ty) as u32 * w + (x - tx) as u32) as usize] |= source;
                        }
                    }
                }
                atlas
                    .insert_caption(key, w, h, &alpha, -(top + yy as i32))
                    .map_err(|e| format!("Caption atlas {e:?}"))?
            };
            out.push(PlacedGlyph {
                ch: parts[0].ch,
                face: parts[0].face,
                x: left + xx as i32,
                slot,
            });
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_assets::{Atlas, GlyphKey, PlacedGlyph};
    fn glyph(atlas: &mut Atlas, ch: char, x: i32, alpha: &[u8], w: u32, h: u32) -> PlacedGlyph {
        let slot = atlas
            .insert(
                GlyphKey {
                    face: 4,
                    size: 24,
                    outline: 0,
                    ch,
                },
                w,
                h,
                alpha,
                0,
                h as i32,
                w as i32,
            )
            .unwrap();
        PlacedGlyph {
            ch,
            face: 4,
            x,
            slot,
        }
    }
    #[test]
    fn overlap_uses_or_not_source_over_and_preserves_sources_and_cached_masks() {
        let mut atlas = Atlas::new(32, 4).unwrap();
        let a = glyph(&mut atlas, 'A', 0, &[32, 80, 128, 64], 2, 2);
        let b = glyph(&mut atlas, 'B', 1, &[160, 16, 128, 32], 2, 2);
        let before = atlas.len();
        let merged = caption_quads(&mut atlas, &[a, b], 4, 24, 0).unwrap();
        assert_eq!(merged.len(), 1);
        let m = merged[0];
        assert_eq!(
            (m.x, m.slot.left, m.slot.top, m.slot.width, m.slot.height),
            (0, 0, 2, 3, 2)
        );
        assert_eq!(
            atlas.alpha_pixel(m.slot.page, m.slot.x + 1, m.slot.y),
            Some(80 | 160)
        );
        assert_eq!(
            atlas.alpha_pixel(m.slot.page, m.slot.x + 1, m.slot.y + 1),
            Some(64 | 128)
        );
        assert_eq!(
            atlas.alpha_pixel(a.slot.page, a.slot.x + 1, a.slot.y),
            Some(80)
        );
        assert_eq!(atlas.len(), before + 1);
        let next = caption_quads(&mut atlas, &[a, b], 4, 24, 0).unwrap();
        assert_eq!(next[0].slot, m.slot);
        assert_eq!(atlas.len(), before + 1);
    }
    #[test]
    fn fallback_surfaces_and_nonoverlapping_glyphs_are_not_merged() {
        let mut atlas = Atlas::new(32, 4).unwrap();
        let a = glyph(&mut atlas, 'A', 0, &[80; 4], 2, 2);
        let mut b = glyph(&mut atlas, 'B', 1, &[160; 4], 2, 2);
        b.face = 5;
        assert_eq!(
            caption_quads(&mut atlas, &[a, b], 4, 24, 0).unwrap().len(),
            2
        );
        b.face = 4;
        b.x = 2;
        assert_eq!(
            caption_quads(&mut atlas, &[a, b], 4, 24, 0).unwrap().len(),
            2
        );
    }
    #[test]
    fn long_connected_masks_tile_without_a_giant_caption_allocation() {
        let mut atlas = Atlas::new(16, 8).unwrap();
        let a = glyph(&mut atlas, 'A', 0, &[64; 32], 8, 4);
        let b = glyph(&mut atlas, 'B', 6, &[128; 32], 8, 4);
        let c = glyph(&mut atlas, 'C', 12, &[32; 32], 8, 4);
        let merged = caption_quads(&mut atlas, &[a, b, c], 4, 24, 0).unwrap();
        assert_eq!(merged.len(), 2);
        assert_eq!(
            (
                merged[0].x,
                merged[0].slot.width,
                merged[1].x,
                merged[1].slot.width
            ),
            (0, 14, 14, 6)
        );
        assert_eq!(
            atlas.alpha_pixel(merged[0].slot.page, merged[0].slot.x + 6, merged[0].slot.y),
            Some(64 | 128)
        );
        assert!(atlas.pages() <= 8);
    }
}
