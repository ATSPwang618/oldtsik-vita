use super::{Atlas, Font, FontMetrics, GlyphKey, ReadStats, Slot};
use crate::pak::Data;
use std::collections::HashMap;
const PATHS: [&str; 8] = [
    "body.ttf",
    "heading.ttf",
    "kai.ttf",
    "sans.ttf",
    "jinling-bold.ttf",
    "jinling-fine.ttf",
    "jinwen-title.ttf",
    "jinwen-title-alt.ttf",
];
#[derive(Clone, Copy, Default, Debug)]
pub struct TextMetrics {
    pub width: i32,
    pub ascent: i32,
    pub descent: i32,
    pub ink_top: i32,
    pub ink_bottom: i32,
}
#[derive(Clone, Copy, Debug)]
pub struct PlacedGlyph {
    pub ch: char,
    pub face: u8,
    pub x: i32,
    pub slot: Slot,
}
pub struct PreparedText {
    pub metrics: TextMetrics,
    pub glyphs: Vec<PlacedGlyph>,
}
pub struct Fonts {
    data: Data,
    faces: [Option<Result<Font, String>>; 8],
    sources: [String; 8],
    coverage: HashMap<(u8, char), u8>,
    metrics: HashMap<(u8, u16), FontMetrics>,
    kerning: HashMap<(u8, u16, char, char), i32>,
    measured_glyphs: HashMap<(u8, u16, char), Slot>,
    measured_runs: HashMap<(u8, u16), HashMap<String, TextMetrics>>,
    measured_run_count: usize,
    pub rasterizations: u64,
}
impl Fonts {
    pub fn new(data: Data) -> Self {
        Self {
            data,
            faces: std::array::from_fn(|_| None),
            sources: std::array::from_fn(|_| String::new()),
            coverage: HashMap::new(),
            metrics: HashMap::new(),
            kerning: HashMap::new(),
            measured_glyphs: HashMap::new(),
            measured_runs: HashMap::new(),
            measured_run_count: 0,
            rasterizations: 0,
        }
    }
    fn font(&mut self, id: u8) -> Result<&mut Font, String> {
        if id >= 8 {
            return Err("Font face out of range".into());
        }
        if self.faces[id as usize].is_none() {
            #[cfg(target_os = "vita")]
            let bundled = if id >= 4 {
                let path = std::path::Path::new("app0:fonts").join(PATHS[id as usize]);
                if path.is_file() {
                    let data = Data::open(std::path::Path::new("app0:fonts"))
                        .map_err(|e| e.to_string())?;
                    self.sources[id as usize] = path.to_string_lossy().into_owned();
                    Some(Font::load(&data, PATHS[id as usize]))
                } else {
                    None
                }
            } else {
                None
            };
            #[cfg(target_os = "vita")]
            let result = bundled.unwrap_or_else(|| {
                Font::load(&self.data, &format!("fonts/{}", PATHS[id as usize]))
            });
            #[cfg(not(target_os = "vita"))]
            let result = Font::load(&self.data, &format!("fonts/{}", PATHS[id as usize]));
            if self.sources[id as usize].is_empty() {
                self.sources[id as usize] = format!("fonts/{}", PATHS[id as usize]);
            }
            self.faces[id as usize] = Some(result);
        }
        match self.faces[id as usize].as_mut().unwrap() {
            Ok(f) => Ok(f),
            Err(e) => Err(e.clone()),
        }
    }
    pub fn describe(&mut self, face: i32, text: &str) -> Result<(i32, String, String), String> {
        let face = u8::try_from(face)
            .ok()
            .filter(|n| *n < 8)
            .ok_or("Invalid font face")?;
        let actual = self.resolve(face, text.chars().next().unwrap_or(' '))?;
        let family = self.font(face)?.family();
        Ok((actual as i32, self.sources[face as usize].clone(), family))
    }
    pub fn has_face(&mut self, id: u8) -> bool {
        self.font(id).is_ok()
    }
    /// Only title face 7 uses Jinwen. UI face 0/1 continues to prefer Jinling.
    pub fn ui_face(&mut self, id: u8) -> u8 {
        match id {
            0 | 1 if self.has_face(4) => 4,
            0 | 1 if self.has_face(5) => 5,
            0 | 1 => 0,
            7 if !self.has_face(7) && self.has_face(6) => 6,
            7 if !self.has_face(7) => 1,
            _ => id,
        }
    }
    pub fn resolve(&mut self, id: u8, ch: char) -> Result<u8, String> {
        if id >= 8 {
            return Err("Font face out of range".into());
        }
        if let Some(&face) = self.coverage.get(&(id, ch)) {
            return Ok(face);
        }
        let candidates = [id, if id == 6 { 7 } else { 5 }, 5, 0, 1];
        let mut selected = None;
        let mut first_readable = None;
        for face in candidates {
            if let Ok(font) = self.font(face) {
                first_readable.get_or_insert(face);
                if font.has(ch) {
                    selected = Some(face);
                    break;
                }
            }
        }
        let selected = match selected {
            Some(face) => face,
            None if first_readable.is_some() => first_readable.unwrap(),
            None => return Err("No readable font face".into()),
        };
        if self.coverage.len() >= 8192 {
            self.coverage.clear();
        }
        self.coverage.insert((id, ch), selected);
        Ok(selected)
    }
    pub fn face_metrics(&mut self, face: u8, size: u16) -> Result<FontMetrics, String> {
        if let Some(&m) = self.metrics.get(&(face, size)) {
            return Ok(m);
        }
        let m = self.font(face)?.metrics(size as u32)?;
        if self.metrics.len() >= 512 {
            self.metrics.clear();
        }
        self.metrics.insert((face, size), m);
        Ok(m)
    }
    pub fn glyph(
        &mut self,
        atlas: &mut Atlas,
        preferred: u8,
        size: u16,
        ch: char,
        outline: u8,
    ) -> Result<(u8, Slot), String> {
        if !(8..=96).contains(&size) || outline > 4 {
            return Err("Invalid glyph size/outline".into());
        }
        let face = self.resolve(preferred, ch)?;
        let key = GlyphKey {
            face,
            size,
            ch,
            outline,
        };
        if let Some(slot) = atlas.get(key) {
            return Ok((face, slot));
        }
        let bitmap = self.font(face)?.glyph(size as u32, ch, outline as u32)?;
        self.rasterizations += 1;
        let slot = atlas
            .insert(
                key,
                bitmap.width,
                bitmap.height,
                &bitmap.alpha,
                bitmap.left,
                bitmap.top,
                bitmap.advance,
            )
            .map_err(|e| format!("Glyph atlas {e:?}"))?;
        if outline == 0 {
            self.remember_glyph_metric(face, size, ch, slot);
        }
        Ok((face, slot))
    }
    fn kern(&mut self, face: u8, size: u16, left: char, right: char) -> Result<i32, String> {
        let key = (face, size, left, right);
        if let Some(&v) = self.kerning.get(&key) {
            return Ok(v);
        }
        let v = self.font(face)?.kerning(size as u32, left, right);
        if self.kerning.len() >= 4096 {
            self.kerning.clear();
        }
        self.kerning.insert(key, v);
        Ok(v)
    }
    fn remember_glyph_metric(&mut self, face: u8, size: u16, ch: char, slot: Slot) {
        if self.measured_glyphs.len() >= 4096 {
            self.measured_glyphs.clear();
        }
        self.measured_glyphs.insert(
            (face, size, ch),
            Slot {
                page: 0,
                x: 0,
                y: 0,
                ..slot
            },
        );
    }
    fn measured_slot(&mut self, preferred: u8, size: u16, ch: char) -> Result<(u8, Slot), String> {
        let face = self.resolve(preferred, ch)?;
        if let Some(&slot) = self.measured_glyphs.get(&(face, size, ch)) {
            return Ok((face, slot));
        }
        // Use exactly the same hinted bitmap bounds as drawing, but retain ONLY
        // metrics: no atlas residency, RGBA upload or frame command allocation.
        let g = self.font(face)?.glyph(size as u32, ch, 0)?;
        self.rasterizations += 1;
        let slot = Slot {
            page: 0,
            x: 0,
            y: 0,
            width: g.width,
            height: g.height,
            left: g.left,
            top: g.top,
            advance: g.advance,
        };
        self.remember_glyph_metric(face, size, ch, slot);
        Ok((face, slot))
    }
    pub fn measure_ui(
        &mut self,
        text: &str,
        preferred: u8,
        size: u16,
    ) -> Result<TextMetrics, String> {
        if let Some(&m) = self
            .measured_runs
            .get(&(preferred, size))
            .and_then(|runs| runs.get(text))
        {
            return Ok(m);
        }
        let result = self.prepare_mode(None, text, preferred, size, 0)?;
        let result = self.adjust_ui(result, preferred, size)?;
        if text.len() <= 256 {
            if self.measured_run_count >= 1024 {
                self.measured_runs.clear();
                self.measured_run_count = 0;
            }
            self.measured_runs
                .entry((preferred, size))
                .or_default()
                .insert(text.into(), result.metrics);
            self.measured_run_count += 1;
        }
        Ok(result.metrics)
    }
    /// Single plain-text run. Parsing rich text and NVL line breaking stays in the
    /// shared game core. Tracking is applied between scalars, not after the tail.
    pub fn prepare(
        &mut self,
        atlas: &mut Atlas,
        text: &str,
        preferred: u8,
        size: u16,
        tracking: i32,
    ) -> Result<PreparedText, String> {
        self.prepare_mode(Some(atlas), text, preferred, size, tracking)
    }
    fn prepare_mode(
        &mut self,
        mut atlas: Option<&mut Atlas>,
        text: &str,
        preferred: u8,
        size: u16,
        tracking: i32,
    ) -> Result<PreparedText, String> {
        if text.len() > 8192
            || !(-16..=64).contains(&tracking)
            || text.chars().any(|c| c.is_control())
        {
            return Err(format!(
                "Invalid/oversized plain text run: bytes={} tracking={} first_control={:?} face={} size={} draw={}",
                text.len(),
                tracking,
                text.chars().find(|c| c.is_control()).map(u32::from),
                preferred,size,atlas.is_some()
            ));
        }
        if preferred >= 8 || !(8..=96).contains(&size) {
            return Err("Invalid font face/size".into());
        }
        let primary = if self.has_face(preferred) {
            preferred
        } else {
            self.resolve(preferred, text.chars().next().unwrap_or(' '))?
        };
        let metrics = self.face_metrics(primary, size)?;
        let mut result = PreparedText {
            metrics: TextMetrics {
                ascent: metrics.ascent,
                descent: metrics.descent,
                ..TextMetrics::default()
            },
            glyphs: Vec::new(),
        };
        let mut previous = None;
        let mut have_ink = false;
        for ch in text.chars() {
            let (face, slot) = match atlas.as_deref_mut() {
                Some(atlas) => self.glyph(atlas, preferred, size, ch, 0)?,
                None => self.measured_slot(preferred, size, ch)?,
            };
            if let Some((old_face, old_ch)) = previous {
                result.metrics.width += tracking;
                if face == old_face {
                    result.metrics.width += self.kern(face, size, old_ch, ch)?;
                }
            }
            result.glyphs.push(PlacedGlyph {
                ch,
                face,
                x: result.metrics.width,
                slot,
            });
            result.metrics.width += slot.advance;
            if slot.width != 0 && slot.height != 0 {
                let top = -slot.top;
                let bottom = top + slot.height as i32;
                if !have_ink {
                    result.metrics.ink_top = top;
                    result.metrics.ink_bottom = bottom;
                    have_ink = true;
                } else {
                    result.metrics.ink_top = result.metrics.ink_top.min(top);
                    result.metrics.ink_bottom = result.metrics.ink_bottom.max(bottom);
                }
            }
            previous = Some((face, ch));
        }
        Ok(result)
    }
    /// Legacy SDL_ttf UI surfaces include left-bearing compensation and ink
    /// beyond the final advance. Keep raw NVL/tracked layout separate.
    pub(crate) fn prepare_ui(
        &mut self,
        atlas: &mut Atlas,
        text: &str,
        preferred: u8,
        size: u16,
    ) -> Result<PreparedText, String> {
        let result = self.prepare(atlas, text, preferred, size, 0)?;
        self.adjust_ui(result, preferred, size)
    }
    fn adjust_ui(
        &mut self,
        mut result: PreparedText,
        preferred: u8,
        size: u16,
    ) -> Result<PreparedText, String> {
        let mut start = 0;
        let mut width = 0;
        while start < result.glyphs.len() {
            let face = result.glyphs[start].face;
            let mut end = start + 1;
            // Existing UI keeps primary runs but isolates missing fallback glyphs.
            while end < result.glyphs.len() && result.glyphs[end].face == face && face == preferred
            {
                end += 1;
            }
            let (mut pen, mut minx, mut maxx) = (0, 0, 0);
            let mut previous = None;
            for g in &mut result.glyphs[start..end] {
                if let Some(left) = previous {
                    pen += self.kern(face, size, left, g.ch)?;
                }
                g.x = pen;
                if g.slot.width > 0 && g.slot.height > 0 {
                    minx = minx.min(pen + g.slot.left);
                    maxx = maxx.max(pen + g.slot.left + g.slot.width as i32);
                }
                pen += g.slot.advance;
                previous = Some(g.ch);
            }
            for g in &mut result.glyphs[start..end] {
                g.x += width - minx;
            }
            width += pen.max(maxx) - minx;
            start = end;
        }
        result.metrics.width = width;
        Ok(result)
    }
    pub fn read_stats(&self) -> ReadStats {
        self.faces
            .iter()
            .filter_map(|f| f.as_ref().and_then(|f| f.as_ref().ok()))
            .fold(ReadStats::default(), |mut s, f| {
                let n = f.stats();
                s.calls += n.calls;
                s.bytes += n.bytes;
                s.io_reads += n.io_reads;
                s.io_bytes += n.io_bytes;
                s.cache_hits += n.cache_hits;
                s
            })
    }
}
