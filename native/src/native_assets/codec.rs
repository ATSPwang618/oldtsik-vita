use crate::pak::{AssetStream, Data};
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    ffi::{c_char, c_void, CStr},
    io::{Read, Seek, SeekFrom},
    ptr::NonNull,
};
const MAX_INPUT: u64 = 16 * 1024 * 1024;
#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct FontMetrics {
    pub ascent: i32,
    pub descent: i32,
    pub height: i32,
}
#[repr(C)]
#[derive(Default)]
struct RawGlyph {
    width: i32,
    height: i32,
    left: i32,
    top: i32,
    advance: i32,
    alpha: *mut u8,
    length: usize,
}
extern "C" {
    fn ngcodec_png_info(
        data: *const u8,
        length: usize,
        width: *mut u32,
        height: *mut u32,
        error: *mut c_char,
        capacity: usize,
    ) -> i32;
    fn ngcodec_png_decode(
        data: *const u8,
        length: usize,
        out: *mut u8,
        size: usize,
        error: *mut c_char,
        capacity: usize,
    ) -> i32;
    fn ngcodec_png_encode(
        width: u32,
        height: u32,
        rgba: *const u8,
        bytes: usize,
        output: *mut u8,
        length: *mut usize,
        error: *mut c_char,
        capacity: usize,
    ) -> i32;
    fn ngfont_open(
        context: *mut c_void,
        length: u64,
        read: extern "C" fn(*mut c_void, u64, *mut u8, usize) -> usize,
        error: *mut c_char,
        capacity: usize,
    ) -> *mut c_void;
    fn ngfont_close(font: *mut c_void);
    fn ngfont_has(font: *mut c_void, codepoint: u32) -> i32;
    fn ngfont_kerning(font: *mut c_void, size: u32, left: u32, right: u32) -> i32;
    fn ngfont_metrics(font: *mut c_void, size: u32, out: *mut FontMetrics) -> i32;
    fn ngfont_raster(
        font: *mut c_void,
        size: u32,
        codepoint: u32,
        outline: u32,
        out: *mut RawGlyph,
    ) -> i32;
    fn ngfont_glyph_free(glyph: *mut RawGlyph);
    fn ngfont_family(font: *mut std::ffi::c_void) -> *const std::os::raw::c_char;
    fn ngfont_error(font: *mut c_void) -> *const c_char;
}
fn error(buffer: &[c_char]) -> String {
    unsafe { CStr::from_ptr(buffer.as_ptr()) }
        .to_string_lossy()
        .into_owned()
}
#[derive(Debug)]
pub struct Png {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}
impl Png {
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        let mut message = [0 as c_char; 192];
        let mut length = 0;
        if unsafe {
            ngcodec_png_encode(
                self.width,
                self.height,
                self.rgba.as_ptr(),
                self.rgba.len(),
                std::ptr::null_mut(),
                &mut length,
                message.as_mut_ptr(),
                message.len(),
            )
        } < 0
        {
            return Err(error(&message));
        }
        if length > 32 * 1024 * 1024 + 65536 {
            return Err("Encoded PNG output budget exceeded".into());
        }
        let mut output = vec![0u8; length];
        if unsafe {
            ngcodec_png_encode(
                self.width,
                self.height,
                self.rgba.as_ptr(),
                self.rgba.len(),
                output.as_mut_ptr(),
                &mut length,
                message.as_mut_ptr(),
                message.len(),
            )
        } < 0
        {
            return Err(error(&message));
        }
        if length > output.len() {
            return Err("Invalid PNG encoder output length".into());
        }
        output.truncate(length);
        Ok(output)
    }
    pub fn load(data: &Data, name: &str) -> Result<Self, String> {
        Self::decode(
            &data
                .read(name, MAX_INPUT)
                .map_err(|e| format!("{name}: {e}"))?,
        )
    }
    pub fn decode(input: &[u8]) -> Result<Self, String> {
        let (mut width, mut height) = (0, 0);
        let mut message = [0 as c_char; 192];
        if unsafe {
            ngcodec_png_info(
                input.as_ptr(),
                input.len(),
                &mut width,
                &mut height,
                message.as_mut_ptr(),
                message.len(),
            )
        } < 0
        {
            return Err(error(&message));
        }
        let bytes = (width as usize)
            .checked_mul(height as usize)
            .and_then(|n| n.checked_mul(4))
            .filter(|&n| n <= 32 * 1024 * 1024)
            .ok_or("PNG output exceeds budget")?;
        let mut rgba = vec![0; bytes];
        if unsafe {
            ngcodec_png_decode(
                input.as_ptr(),
                input.len(),
                rgba.as_mut_ptr(),
                rgba.len(),
                message.as_mut_ptr(),
                message.len(),
            )
        } < 0
        {
            return Err(error(&message));
        }
        Ok(Self {
            width,
            height,
            rgba,
        })
    }
}
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct ReadStats {
    pub calls: u64,
    pub bytes: u64,
    pub io_reads: u64,
    pub io_bytes: u64,
    pub cache_hits: u64,
}
const FONT_WINDOW_BYTES: usize = 4 * 1024;
const FONT_WINDOWS: usize = 16;
struct FontWindow {
    start: u64,
    bytes: Vec<u8>,
}
struct FontSource {
    stream: AssetStream,
    windows: VecDeque<FontWindow>,
}
struct FontIo {
    source: RefCell<FontSource>,
    stats: Cell<ReadStats>,
    failed: Cell<bool>,
}
extern "C" fn font_read(context: *mut c_void, offset: u64, out: *mut u8, count: usize) -> usize {
    if context.is_null() || out.is_null() || count == 0 {
        return 0;
    }
    // The C FreeType bridge only calls on the Font's owner thread. The pinned Box
    // remains alive until after FT_Done_Face, including failed open cleanup.
    let io = unsafe { &*context.cast::<FontIo>() };
    let Ok(mut source) = io.source.try_borrow_mut() else {
        io.failed.set(true);
        return 0;
    };
    let mut stats = io.stats.get();
    stats.calls = stats.calls.saturating_add(1);
    if offset > source.stream.len() || count as u64 > source.stream.len() - offset {
        io.failed.set(true);
        return 0;
    }
    let bytes = unsafe { std::slice::from_raw_parts_mut(out, count) };
    let mut copied = 0;
    while copied < count {
        let at = offset + copied as u64;
        let hit = source
            .windows
            .iter()
            .position(|w| at >= w.start && at < w.start + w.bytes.len() as u64);
        let window = if let Some(index) = hit {
            stats.cache_hits = stats.cache_hits.saturating_add(1);
            source.windows.remove(index).unwrap()
        } else {
            // Sixteen small LRU windows retain cmap/loca/glyf tables together.
            // Total retained font input remains <=64 KiB per opened face.
            let mut window = if source.windows.len() == FONT_WINDOWS {
                source.windows.pop_back().unwrap()
            } else {
                FontWindow {
                    start: 0,
                    bytes: Vec::new(),
                }
            };
            window.start = at / FONT_WINDOW_BYTES as u64 * FONT_WINDOW_BYTES as u64;
            let n = (source.stream.len() - window.start).min(FONT_WINDOW_BYTES as u64) as usize;
            window.bytes.resize(n, 0);
            stats.io_reads = stats.io_reads.saturating_add(1);
            if source
                .stream
                .seek(SeekFrom::Start(window.start))
                .and_then(|_| source.stream.read_exact(&mut window.bytes))
                .is_err()
            {
                io.failed.set(true);
                io.stats.set(stats);
                return 0;
            }
            stats.io_bytes = stats.io_bytes.saturating_add(n as u64);
            window
        };
        source.windows.push_front(window);
        let window = &source.windows[0];
        let index = (at - window.start) as usize;
        let n = (count - copied).min(window.bytes.len() - index);
        bytes[copied..copied + n].copy_from_slice(&window.bytes[index..index + n]);
        copied += n;
    }
    stats.bytes = stats.bytes.saturating_add(copied as u64);
    io.stats.set(stats);
    copied
}
/// Stream-backed font, not a whole-file memory copy. RefCell enforces !Sync;
/// the opaque raw pointer also prevents Send across the graphics owner thread.
pub struct Font {
    raw: NonNull<c_void>,
    io: Box<FontIo>,
}
pub struct Glyph {
    pub width: u32,
    pub height: u32,
    pub left: i32,
    pub top: i32,
    pub advance: i32,
    pub alpha: Vec<u8>,
}
impl Font {
    pub fn load(data: &Data, name: &str) -> Result<Self, String> {
        Self::from_stream(data.stream(name).map_err(|e| format!("{name}: {e}"))?)
    }
    pub fn from_stream(stream: AssetStream) -> Result<Self, String> {
        let length = stream.len();
        let mut io = Box::new(FontIo {
            source: RefCell::new(FontSource {
                stream,
                windows: VecDeque::new(),
            }),
            stats: Cell::new(ReadStats::default()),
            failed: Cell::new(false),
        });
        let mut message = [0 as c_char; 192];
        let ptr = unsafe {
            ngfont_open(
                (&mut *io as *mut FontIo).cast(),
                length,
                font_read,
                message.as_mut_ptr(),
                message.len(),
            )
        };
        let raw = NonNull::new(ptr).ok_or_else(|| error(&message))?;
        Ok(Self { raw, io })
    }
    fn check(&self, result: i32) -> Result<(), String> {
        if result < 0 || self.io.failed.get() {
            Err(unsafe { CStr::from_ptr(ngfont_error(self.raw.as_ptr())) }
                .to_string_lossy()
                .into_owned())
        } else {
            Ok(())
        }
    }
    pub fn family(&self) -> String {
        unsafe {
            std::ffi::CStr::from_ptr(ngfont_family(self.raw.as_ptr().cast()))
                .to_string_lossy()
                .into_owned()
        }
    }
    pub fn has(&self, ch: char) -> bool {
        unsafe { ngfont_has(self.raw.as_ptr(), ch as u32) > 0 }
    }
    pub fn kerning(&mut self, size: u32, left: char, right: char) -> i32 {
        unsafe { ngfont_kerning(self.raw.as_ptr(), size, left as u32, right as u32) }
    }
    pub fn metrics(&mut self, size: u32) -> Result<FontMetrics, String> {
        let mut m = FontMetrics::default();
        self.check(unsafe { ngfont_metrics(self.raw.as_ptr(), size, &mut m) })?;
        Ok(m)
    }
    pub fn glyph(&mut self, size: u32, ch: char, outline: u32) -> Result<Glyph, String> {
        let mut g = RawGlyph::default();
        let result = unsafe { ngfont_raster(self.raw.as_ptr(), size, ch as u32, outline, &mut g) };
        if let Err(e) = self.check(result) {
            unsafe { ngfont_glyph_free(&mut g) };
            return Err(e);
        }
        let valid = g.width >= 0
            && g.height >= 0
            && g.length == (g.width as usize) * (g.height as usize)
            && g.length <= 512 * 512
            && (g.length == 0 || !g.alpha.is_null());
        if !valid {
            unsafe { ngfont_glyph_free(&mut g) };
            return Err("Invalid native glyph buffer".into());
        }
        let alpha = if g.length == 0 {
            Vec::new()
        } else {
            unsafe { std::slice::from_raw_parts(g.alpha, g.length) }.to_vec()
        };
        let out = Glyph {
            width: g.width as u32,
            height: g.height as u32,
            left: g.left,
            top: g.top,
            advance: g.advance,
            alpha,
        };
        unsafe { ngfont_glyph_free(&mut g) };
        Ok(out)
    }
    pub fn stats(&self) -> ReadStats {
        self.io.stats.get()
    }
}
impl Drop for Font {
    fn drop(&mut self) {
        unsafe {
            ngfont_close(self.raw.as_ptr());
        }
    }
}

#[cfg(test)]
mod stream_cache_tests {
    use super::*;
    #[test]
    fn bounded_font_cache_retains_separate_tables_and_handles_crossings_and_eof() {
        let root = std::env::temp_dir().join(format!("bg-font-window-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let expected: Vec<u8> = (0..270123usize)
            .map(|i| ((i * 17 + i / 997) % 251) as u8)
            .collect();
        std::fs::write(root.join("font-data.bin"), &expected).unwrap();
        let data = Data::open(&root).unwrap();
        let mut io = Box::new(FontIo {
            source: RefCell::new(FontSource {
                stream: data.stream("font-data.bin").unwrap(),
                windows: VecDeque::new(),
            }),
            stats: Cell::new(ReadStats::default()),
            failed: Cell::new(false),
        });
        let context = (&mut *io as *mut FontIo).cast();
        for _ in 0..8 {
            for offset in [0u64, 70000, 140000, 210000] {
                let mut got = [0u8; 19];
                assert_eq!(
                    font_read(context, offset, got.as_mut_ptr(), got.len()),
                    got.len()
                );
                assert_eq!(
                    got.as_slice(),
                    &expected[offset as usize..offset as usize + got.len()]
                );
            }
        }
        assert!(
            io.stats.get().io_reads <= 4,
            "separate font tables should coexist in bounded cache: {:?}",
            io.stats.get()
        );
        for (offset, n) in [
            (4090u64, 17usize),
            (8190, 17),
            (65530, 40),
            (262140, 100),
            (270100, 23),
        ] {
            let mut got = vec![0; n];
            assert_eq!(font_read(context, offset, got.as_mut_ptr(), n), n);
            assert_eq!(got, &expected[offset as usize..offset as usize + n]);
        }
        let mut got = [99u8; 24];
        assert_eq!(font_read(context, 270100, got.as_mut_ptr(), 24), 0);
        assert_eq!(got, [99; 24]);
        assert!(io.failed.get());
        drop(io);
        std::fs::remove_dir_all(root).unwrap();
    }
}
