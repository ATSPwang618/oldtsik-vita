use std::collections::HashMap;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GlyphKey {
    pub face: u8,
    pub size: u16,
    pub outline: u8,
    pub ch: char,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AtlasError {
    InvalidConfig,
    InvalidBitmap,
    Oversized,
    Full,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slot {
    pub page: usize,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub left: i32,
    pub top: i32,
    pub advance: i32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dirty {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct CaptionKey {
    pub face: u8,
    pub size: u16,
    pub outline: u8,
    pub parts: Vec<(char, i32)>,
    pub tile: (u32, u32),
}
const CAPTION_KEY_BUDGET: usize = 256 * 1024;
struct Page {
    alpha: Vec<u8>,
    x: u32,
    y: u32,
    row: u32,
    dirty: Option<Dirty>,
}
pub struct Atlas {
    side: u32,
    limit: usize,
    pages: Vec<Page>,
    entries: HashMap<GlyphKey, Slot>,
    exhausted: bool,
    captions: HashMap<CaptionKey, Slot>,
    caption_key_bytes: usize,
}
impl Atlas {
    pub fn new(side: u32, limit: usize) -> Result<Self, AtlasError> {
        if !(16..=1024).contains(&side) || !side.is_power_of_two() || limit == 0 || limit > 8 {
            return Err(AtlasError::InvalidConfig);
        }
        Ok(Self {
            side,
            limit,
            pages: Vec::with_capacity(limit),
            entries: HashMap::new(),
            exhausted: false,
            captions: HashMap::new(),
            caption_key_bytes: 0,
        })
    }
    pub(crate) fn exhausted(&self) -> bool {
        self.exhausted
    }
    /// Only the scoped frame owner may reset; existing command buffers must
    /// have been dropped before any cached texture pixels can be replaced.
    pub(crate) fn recycle(&mut self) {
        self.entries.clear();
        self.captions.clear();
        self.caption_key_bytes = 0;
        self.pages.clear();
        self.exhausted = false;
    }
    pub fn side(&self) -> u32 {
        self.side
    }
    pub fn pages(&self) -> usize {
        self.pages.len()
    }
    pub fn len(&self) -> usize {
        self.entries.len() + self.captions.len()
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty() && self.captions.is_empty()
    }
    pub fn get(&self, key: GlyphKey) -> Option<Slot> {
        self.entries.get(&key).copied()
    }
    fn placement(page: &Page, side: u32, w: u32, h: u32) -> Option<(u32, u32, u32)> {
        let (mut x, mut y, mut row) = (page.x, page.y, page.row);
        if x + w > side {
            x = 0;
            y = y.checked_add(row)?;
            row = 0;
        }
        if y + h > side {
            return None;
        }
        Some((x, y, row.max(h)))
    }
    #[allow(clippy::too_many_arguments)]
    pub fn insert(
        &mut self,
        key: GlyphKey,
        width: u32,
        height: u32,
        alpha: &[u8],
        left: i32,
        top: i32,
        advance: i32,
    ) -> Result<Slot, AtlasError> {
        if let Some(slot) = self.get(key) {
            return Ok(slot);
        }
        let slot = self.place(width, height, alpha, left, top, advance)?;
        self.entries.insert(key, slot);
        Ok(slot)
    }
    pub(crate) fn caption(&self, key: &CaptionKey) -> Option<Slot> {
        self.captions.get(key).copied()
    }
    pub(crate) fn insert_caption(
        &mut self,
        key: CaptionKey,
        width: u32,
        height: u32,
        alpha: &[u8],
        top: i32,
    ) -> Result<Slot, AtlasError> {
        if let Some(slot) = self.caption(&key) {
            return Ok(slot);
        }
        let bytes = std::mem::size_of::<CaptionKey>()
            + key.parts.len() * std::mem::size_of::<(char, i32)>();
        if bytes > CAPTION_KEY_BUDGET - self.caption_key_bytes {
            self.exhausted = true;
            return Err(AtlasError::Full);
        }
        let slot = self.place(width, height, alpha, 0, top, 0)?;
        self.captions.insert(key, slot);
        self.caption_key_bytes += bytes;
        Ok(slot)
    }
    #[allow(clippy::too_many_arguments)]
    fn place(
        &mut self,
        width: u32,
        height: u32,
        alpha: &[u8],
        left: i32,
        top: i32,
        advance: i32,
    ) -> Result<Slot, AtlasError> {
        let expected = (width as usize)
            .checked_mul(height as usize)
            .ok_or(AtlasError::InvalidBitmap)?;
        if alpha.len() != expected {
            return Err(AtlasError::InvalidBitmap);
        }
        if width > self.side - 2 || height > self.side - 2 {
            return Err(AtlasError::Oversized);
        }
        if self.len() >= 8192 {
            self.exhausted = true;
            return Err(AtlasError::Full);
        }
        let mut slot = Slot {
            page: 0,
            x: 0,
            y: 0,
            width,
            height,
            left,
            top,
            advance,
        };
        if width != 0 && height != 0 {
            let w = width + 2;
            let h = height + 2;
            let found = self
                .pages
                .iter()
                .enumerate()
                .find_map(|(i, p)| Self::placement(p, self.side, w, h).map(|pos| (i, pos)));
            let (index, (x, y, row)) = if let Some(found) = found {
                found
            } else {
                if self.pages.len() == self.limit {
                    self.exhausted = true;
                    return Err(AtlasError::Full);
                }
                self.pages.push(Page {
                    alpha: vec![0; (self.side * self.side) as usize],
                    x: 0,
                    y: 0,
                    row: 0,
                    dirty: Some(Dirty {
                        x: 0,
                        y: 0,
                        width: self.side,
                        height: self.side,
                    }),
                });
                (self.pages.len() - 1, (0, 0, h))
            };
            let page = &mut self.pages[index];
            for line in 0..height {
                let dst = ((y + 1 + line) * self.side + x + 1) as usize;
                let src = (line * width) as usize;
                page.alpha[dst..dst + width as usize]
                    .copy_from_slice(&alpha[src..src + width as usize]);
            }
            let region = Dirty {
                x,
                y,
                width: w,
                height: h,
            };
            page.dirty = Some(page.dirty.map_or(region, |old| {
                let xx = x.min(old.x);
                let yy = y.min(old.y);
                Dirty {
                    x: xx,
                    y: yy,
                    width: (x + w).max(old.x + old.width) - xx,
                    height: (y + h).max(old.y + old.height) - yy,
                }
            }));
            page.x = x + w;
            page.y = y;
            page.row = row;
            slot.page = index;
            slot.x = x + 1;
            slot.y = y + 1;
        }
        Ok(slot)
    }
    pub fn missing_uploads(&self) -> Vec<(usize, Dirty)> {
        self.pages
            .iter()
            .enumerate()
            .filter_map(|(i, p)| p.dirty.map(|d| (i, d)))
            .collect()
    }
    pub fn mark_uploaded(&mut self, page: usize) -> Result<(), AtlasError> {
        self.pages
            .get_mut(page)
            .ok_or(AtlasError::InvalidBitmap)?
            .dirty = None;
        Ok(())
    }
    pub fn alpha_pixel(&self, page: usize, x: u32, y: u32) -> Option<u8> {
        if x >= self.side || y >= self.side {
            return None;
        }
        self.pages
            .get(page)
            .map(|p| p.alpha[(y * self.side + x) as usize])
    }
    pub fn rgba_region(&self, page: usize, r: Dirty) -> Result<Vec<u8>, AtlasError> {
        let source = self.pages.get(page).ok_or(AtlasError::InvalidBitmap)?;
        if r.width == 0
            || r.height == 0
            || r.x.checked_add(r.width).is_none_or(|n| n > self.side)
            || r.y.checked_add(r.height).is_none_or(|n| n > self.side)
        {
            return Err(AtlasError::InvalidBitmap);
        }
        let mut out = Vec::with_capacity((r.width * r.height * 4) as usize);
        for y in r.y..r.y + r.height {
            for x in r.x..r.x + r.width {
                out.extend_from_slice(&[255, 255, 255, source.alpha[(y * self.side + x) as usize]]);
            }
        }
        Ok(out)
    }
}
