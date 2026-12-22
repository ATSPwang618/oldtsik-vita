//! Bounded player-image residency. A frame pins every resolved texture, so LRU
//! eviction can never invalidate an already encoded image in that same frame.
use super::{BuiltinImage, Png};
use crate::{pak::Data, render2d::TextureId};
use std::{
    collections::{HashMap, HashSet},
    io::Read,
    path::{Path, PathBuf},
};
const MAX_IMAGES: usize = 40;
pub trait ImageUpload {
    type Texture;
    fn upload(&mut self, width: u32, height: u32, rgba: &[u8]) -> Result<Self::Texture, String>;
    fn id(texture: &Self::Texture) -> TextureId;
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ImageFilter {
    pub ambient: [u8; 3],
    pub mono: Option<[u8; 3]>,
}
impl Default for ImageFilter {
    fn default() -> Self {
        Self {
            ambient: [255; 3],
            mono: None,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImageView {
    pub id: TextureId,
    pub size: (u32, u32),
    pub luma: i32,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ImageStats {
    pub entries: usize,
    pub resident_bytes: usize,
    pub pinned: usize,
    pub loads: u64,
    pub uploads: u64,
    pub evictions: u64,
}
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Key {
    path: String,
    filter: ImageFilter,
}
struct Entry<T> {
    texture: T,
    size: (u32, u32),
    luma: i32,
    bytes: usize,
    used: u64,
}
struct Root {
    given: PathBuf,
    canonical: PathBuf,
}
impl Root {
    fn open(path: &Path) -> Result<Self, String> {
        let canonical = path.canonicalize().map_err(|e| e.to_string())?;
        if !canonical.is_dir() {
            return Err("Auxiliary root is not a directory".into());
        }
        Ok(Self {
            given: path.into(),
            canonical,
        })
    }
    fn read(&self, path: &Path) -> Result<Png, String> {
        let resolved = path.canonicalize().map_err(|e| e.to_string())?;
        if !resolved.starts_with(&self.canonical) {
            return Err("Auxiliary image escapes its explicit root".into());
        }
        if !resolved.metadata().map_err(|e| e.to_string())?.is_file() {
            return Err("Auxiliary image is not a regular file".into());
        }
        let mut f = std::fs::File::open(resolved).map_err(|e| e.to_string())?;
        let len = f.metadata().map_err(|e| e.to_string())?.len();
        if len > 16 * 1024 * 1024 {
            return Err("Auxiliary PNG input exceeds budget".into());
        }
        let mut bytes = Vec::new();
        f.by_ref()
            .take(16 * 1024 * 1024 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        Png::decode(&bytes)
    }
}
fn valid_thumbnail_name(name: &str) -> bool {
    let slot = if let Some(localized) = name
        .strip_prefix("en-")
        .or_else(|| name.strip_prefix("ja-"))
    {
        let Some((edition, slot)) = localized.split_once('-') else {
            return false;
        };
        if edition.len() != 64
            || !edition
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return false;
        }
        slot
    } else {
        name
    };
    slot.len() == 12
        && slot.starts_with("slot-")
        && slot.ends_with(".png")
        && slot.as_bytes()[5..8].iter().all(u8::is_ascii_digit)
}

pub struct ImageCache<U: ImageUpload> {
    data: Data,
    uploader: U,
    budget: usize,
    entries: HashMap<Key, Entry<U::Texture>>,
    stats: ImageStats,
    clock: u64,
    project: Option<Root>,
    thumbnails: Option<Root>,
    thumbnail_epoch: u64,
}
impl<U: ImageUpload> ImageCache<U> {
    pub fn new(data: Data, uploader: U, budget: usize) -> Result<Self, String> {
        if !(4096..=32 * 1024 * 1024).contains(&budget) {
            return Err("Image residency budget must be 4KiB..32MiB".into());
        }
        Ok(Self {
            data,
            uploader,
            budget,
            entries: HashMap::new(),
            stats: ImageStats::default(),
            clock: 0,
            project: None,
            thumbnails: None,
            thumbnail_epoch: 0,
        })
    }
    /// Explicit read-only additional namespaces, never arbitrary file access.
    pub fn with_auxiliary_roots(
        mut self,
        project: Option<&Path>,
        thumbnails: Option<&Path>,
    ) -> Result<Self, String> {
        // Consumes self, so no live frame can pin entries during root replacement.
        // Validate new roots before releasing any previous cache ownership.
        let new_project = project.map(Root::open).transpose()?;
        let new_thumbnails = thumbnails.map(Root::open).transpose()?;
        let keys: Vec<_> = self
            .entries
            .keys()
            .filter(|k| k.path.starts_with("\0project:") || k.path.starts_with("\0thumbnail:"))
            .cloned()
            .collect();
        for key in keys {
            if let Some(entry) = self.entries.remove(&key) {
                self.stats.resident_bytes -= entry.bytes;
                self.stats.evictions = self.stats.evictions.saturating_add(1);
            }
        }
        self.project = new_project;
        self.thumbnails = new_thumbnails;
        Ok(self)
    }
    /// Call after successful native save/thumbnail publication. Metadata alone
    /// cannot distinguish same-size rewrites within a coarse FAT timestamp tick.
    /// &mut self is unavailable while a ReadyPaintFrame pins older thumbnails.
    pub fn invalidate_thumbnails(&mut self) {
        self.thumbnail_epoch = self.thumbnail_epoch.saturating_add(1);
    }
    pub fn statistics(&self) -> ImageStats {
        ImageStats {
            entries: self.entries.len(),
            ..self.stats
        }
    }
    pub fn frame(&mut self) -> FrameImages<'_, U> {
        FrameImages {
            cache: self,
            pinned: HashSet::new(),
        }
    }
}
/// Hold this guard until its commands have been submitted. ReadyPaintFrame
/// retains it together with text-page ownership for the normal renderer path.
pub struct FrameImages<'c, U: ImageUpload> {
    cache: &'c mut ImageCache<U>,
    pinned: HashSet<Key>,
}
impl<U: ImageUpload> FrameImages<'_, U> {
    pub fn statistics(&self) -> ImageStats {
        ImageStats {
            pinned: self.pinned.len(),
            ..self.cache.statistics()
        }
    }
    pub fn get(&mut self, path: &str, filter: ImageFilter) -> Result<ImageView, String> {
        if let Some(bytes) = crate::sky::png(path) {
            // Cache independently of the current story's ambient filter.
            return self.resolve(
                Key {
                    path: format!("\0builtin:{path}"),
                    filter: ImageFilter::default(),
                },
                |_| Png::decode(bytes),
            );
        }
        if let Some(name) = path.strip_prefix("app0:thanks/") {
            if !["logo-1.png", "logo-2.png", "logo-3.png", "logo-4.png"].contains(&name) {
                return Err("Invalid project logo name".into());
            }
            let root = self
                .cache
                .project
                .as_ref()
                .ok_or("Project image root not configured")?;
            let file = root.given.join("thanks").join(name);
            let root = Root {
                given: root.given.clone(),
                canonical: root.canonical.clone(),
            };
            return self.resolve(
                Key {
                    path: format!("\0project:{name}"),
                    filter,
                },
                |_| root.read(&file),
            );
        }
        if let Some(root) = &self.cache.thumbnails {
            if let Ok(relative) = Path::new(path).strip_prefix(&root.given) {
                let name = relative.to_str().ok_or("Non UTF8 thumbnail name")?;
                if !valid_thumbnail_name(name) {
                    return Err("Invalid save thumbnail name".into());
                }
                let file = root.given.join(name);
                let metadata = file.metadata().map_err(|e| e.to_string())?;
                let modified = metadata
                    .modified()
                    .map_err(|e| e.to_string())?
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_err(|e| e.to_string())?
                    .as_nanos();
                let stamp = (metadata.len(), modified, self.cache.thumbnail_epoch);
                let root = Root {
                    given: root.given.clone(),
                    canonical: root.canonical.clone(),
                };
                return self.resolve(
                    Key {
                        path: format!("\0thumbnail:{name}:{}:{}:{}", stamp.0, stamp.1, stamp.2),
                        filter,
                    },
                    |_| root.read(&file),
                );
            }
        }
        let path = self
            .cache
            .data
            .logical_name(path)
            .map_err(|e| e.to_string())?;
        let key = Key {
            path: path.clone(),
            filter,
        };
        self.resolve(key, |data| Png::load(data, &path))
    }
    pub fn optional(
        &mut self,
        path: &str,
        filter: ImageFilter,
    ) -> Result<Option<ImageView>, String> {
        let name = self
            .cache
            .data
            .logical_name(path)
            .map_err(|e| e.to_string())?;
        if !self.cache.data.has(&name) {
            return Ok(None);
        }
        self.get(&name, filter).map(Some)
    }
    pub fn builtin(&mut self, image: BuiltinImage) -> Result<ImageView, String> {
        let key = Key {
            path: format!("\0builtin:{}", image.name()),
            filter: ImageFilter::default(),
        };
        self.resolve(key, |_| image.decode())
    }
    fn resolve(
        &mut self,
        key: Key,
        decode: impl FnOnce(&Data) -> Result<Png, String>,
    ) -> Result<ImageView, String> {
        self.cache.clock = self.cache.clock.saturating_add(1);
        if let Some(entry) = self.cache.entries.get_mut(&key) {
            entry.used = self.cache.clock;
            self.pinned.insert(key);
            return Ok(ImageView {
                id: U::id(&entry.texture),
                size: entry.size,
                luma: entry.luma,
            });
        }
        self.cache.stats.loads = self.cache.stats.loads.saturating_add(1);
        let mut png = decode(&self.cache.data)?;
        let bytes = allocation_bytes(png.width, png.height)?;
        if bytes > self.cache.budget {
            return Err("Image exceeds residency budget".into());
        }
        filter_pixels(&mut png, key.filter);
        let luma = reading_luma(&png);
        let evictable: usize = self
            .cache
            .entries
            .iter()
            .filter(|(k, _)| !self.pinned.contains(*k))
            .map(|(_, e)| e.bytes)
            .sum();
        if self.cache.stats.resident_bytes - evictable + bytes > self.cache.budget
            || self.pinned.len() >= MAX_IMAGES
        {
            return Err(
                "Visible image set exceeds residency budget/slots; pinned textures retained".into(),
            );
        }
        while self.cache.stats.resident_bytes + bytes > self.cache.budget
            || self.cache.entries.len() >= MAX_IMAGES
        {
            let victim = self
                .cache
                .entries
                .iter()
                .filter(|(k, _)| !self.pinned.contains(*k))
                .min_by_key(|(_, e)| e.used)
                .map(|(k, _)| k.clone())
                .ok_or("No unpinned image victim")?;
            let entry = self.cache.entries.remove(&victim).unwrap();
            self.cache.stats.resident_bytes -= entry.bytes;
            self.cache.stats.evictions = self.cache.stats.evictions.saturating_add(1);
            drop(entry);
        }
        let texture = self
            .cache
            .uploader
            .upload(png.width, png.height, &png.rgba)?;
        let view = ImageView {
            id: U::id(&texture),
            size: (png.width, png.height),
            luma,
        };
        if view.id.0 == 0 {
            return Err("Image uploader returned reserved white texture".into());
        }
        self.cache.entries.insert(
            key.clone(),
            Entry {
                texture,
                size: view.size,
                luma,
                bytes,
                used: self.cache.clock,
            },
        );
        self.pinned.insert(key);
        self.cache.stats.resident_bytes += bytes;
        self.cache.stats.uploads = self.cache.stats.uploads.saturating_add(1);
        Ok(view)
    }
}
// Match device.c row/alignment accounting (not just width*height*4). The native
// device's shared texture+depth budget remains an additional hard limit.
fn allocation_bytes(w: u32, h: u32) -> Result<usize, String> {
    if w == 0 || h == 0 || w > 4096 || h > 4096 {
        return Err("Invalid image allocation dimensions".into());
    }
    let raw = ((w as usize + 7) & !7) * h as usize * 4;
    let align = if raw >= 256 * 1024 { 256 * 1024 } else { 4096 };
    Ok((raw + align - 1) & !(align - 1))
}
fn filter_pixels(png: &mut Png, filter: ImageFilter) {
    if filter == ImageFilter::default() {
        return;
    }
    for pixel in png.rgba.as_chunks_mut::<4>().0 {
        let mut rgb = [0u32; 3];
        for c in 0..3 {
            rgb[c] = pixel[c] as u32 * filter.ambient[c] as u32 / 255;
        }
        if let Some(mono) = filter.mono {
            let gray = (rgb[0] * 299 + rgb[1] * 587 + rgb[2] * 114) / 1000;
            for c in 0..3 {
                rgb[c] = gray * mono[c] as u32 / 255;
            }
        }
        for c in 0..3 {
            pixel[c] = rgb[c] as u8;
        }
    }
}
fn reading_luma(png: &Png) -> i32 {
    let mut sum = 0u32;
    for row in 0..12 {
        let y = png.height * (24 + row * 9) / 192;
        for col in 0..16 {
            let x = png.width * (28 + col * 9) / 192;
            let i = ((y * png.width + x) * 4) as usize;
            let p = &png.rgba[i..i + 4];
            sum += (p[0] as u32 * 54 + p[1] as u32 * 183 + p[2] as u32 * 19) * p[3] as u32 / 255;
        }
    }
    ((sum + 16 * 12 * 128) / (16 * 12 * 256)) as i32
}
#[cfg(all(target_os = "vita", feature = "native-gxm"))]
impl ImageUpload for super::GxmUpload {
    type Texture = crate::native_gxm::Texture;
    fn upload(&mut self, w: u32, h: u32, rgba: &[u8]) -> Result<Self::Texture, String> {
        self.0.upload_rgba(w, h, rgba)
    }
    fn id(texture: &Self::Texture) -> TextureId {
        texture.id()
    }
}

#[cfg(test)]
mod localized_thumbnail_tests {
    use super::valid_thumbnail_name;

    #[test]
    fn accepts_only_legacy_or_version_scoped_thumbnail_names() {
        let edition = "0123456789abcdef".repeat(4);
        assert!(valid_thumbnail_name("slot-001.png"));
        assert!(valid_thumbnail_name(&format!("en-{edition}-slot-001.png")));
        assert!(valid_thumbnail_name(&format!("ja-{edition}-slot-999.png")));
        for invalid in [
            "en-short-slot-001.png",
            "en-0123456789ABCDEF0123456789abcdef0123456789abcdef0123456789abcdef-slot-001.png",
            "fr-0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef-slot-001.png",
            "en-0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef-../slot-001.png",
            "ja-0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef-slot-1000.png",
        ] {
            assert!(!valid_thumbnail_name(invalid), "accepted {invalid}");
        }
    }
}
