//! Read-only, indexed TSIPAK01 data. Each reader has an independent cursor.
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    rc::Rc,
};
pub const NAME: &str = "Tsukihime-classic.pak";
const MAX_SIZE: u64 = i32::MAX as u64;
#[derive(Clone)]
pub struct Data {
    root: PathBuf,
    pack: Option<Rc<Pack>>,
}
struct Pack {
    path: PathBuf,
    size: u64,
    entries: BTreeMap<String, (u64, u64)>,
}
fn invalid(reason: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, reason)
}
fn absent() -> io::Error {
    io::Error::from(io::ErrorKind::NotFound)
}
pub fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 512
        && !name.contains(['\\', ':'])
        && !name.chars().any(char::is_control)
        && name.split('/').all(|p| !matches!(p, "" | "." | ".."))
        && !name
            .split('/')
            .next()
            .is_some_and(|p| p.eq_ignore_ascii_case("saves") || p.eq_ignore_ascii_case(NAME))
}
impl Pack {
    fn load(path: PathBuf) -> io::Result<Self> {
        let mut f = File::open(&path)?;
        let meta = f.metadata()?;
        let size = meta.len();
        if !meta.is_file() || !(16..=MAX_SIZE).contains(&size) {
            return Err(invalid("invalid PAK file size"));
        }
        let mut header = [0; 16];
        f.read_exact(&mut header)?;
        if &header[..8] != b"TSIPAK01" {
            return Err(invalid("unsupported PAK header"));
        }
        let count = u32::from_le_bytes(header[8..12].try_into().unwrap()) as usize;
        let len = u32::from_le_bytes(header[12..16].try_into().unwrap()) as usize;
        if !(1..=8192).contains(&count)
            || !(count * 19..=4 * 1024 * 1024).contains(&len)
            || len as u64 + 16 >= size
        {
            return Err(invalid("invalid PAK index size"));
        }
        let mut index = vec![0; len];
        f.read_exact(&mut index)?;
        let mut rows = index.as_slice();
        let mut offset = 16 + len as u64;
        let mut entries = BTreeMap::new();
        let mut folded = BTreeSet::new();
        let mut last = "";
        for _ in 0..count {
            let row = rows
                .get(..18)
                .ok_or_else(|| invalid("truncated PAK index"))?;
            let start = u64::from_le_bytes(row[..8].try_into().unwrap());
            let length = u64::from_le_bytes(row[8..16].try_into().unwrap());
            let name_len = u16::from_le_bytes(row[16..18].try_into().unwrap()) as usize;
            let bytes = rows
                .get(18..18 + name_len)
                .ok_or_else(|| invalid("truncated PAK name"))?;
            let name = std::str::from_utf8(bytes).map_err(|_| invalid("invalid PAK UTF-8"))?;
            if !valid_name(name)
                || name <= last
                || !folded.insert(name.to_ascii_lowercase())
                || start != offset
                || length == 0
                || length > size - offset
            {
                return Err(invalid("invalid PAK entry name or range"));
            }
            entries.insert(name.to_owned(), (start, length));
            last = name;
            offset += length;
            rows = &rows[18 + name_len..];
        }
        if !rows.is_empty() || offset != size {
            return Err(invalid("inconsistent PAK index or file size"));
        }
        Ok(Self {
            path,
            size,
            entries,
        })
    }
}
impl Data {
    pub fn open(root: &Path) -> io::Result<Self> {
        let path = root.join(NAME);
        let pack = match path.symlink_metadata() {
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => return Err(e),
            Ok(_) => Some(Rc::new(Pack::load(path)?)),
        };
        Ok(Self {
            root: root.into(),
            pack,
        })
    }
    /// Resolve the current Media path forms without accepting arbitrary files:
    /// logical names, packed @tsipak/name, or paths rooted under this Data.
    pub fn logical_name(&self, path: &str) -> io::Result<String> {
        let name = if let Some(name) = path.strip_prefix("@tsipak/") {
            if !self.packed() {
                return Err(invalid("PAK path used with loose data"));
            }
            name.to_owned()
        } else if let Ok(relative) = Path::new(path).strip_prefix(&self.root) {
            relative
                .to_str()
                .ok_or_else(|| invalid("non UTF8 resource path"))?
                .replace('\\', "/")
        } else {
            path.to_owned()
        };
        if !valid_name(&name) {
            return Err(invalid("resource path outside data namespace"));
        }
        Ok(name)
    }
    pub fn packed(&self) -> bool {
        self.pack.is_some()
    }
    pub fn len(&self, name: &str) -> io::Result<u64> {
        if !valid_name(name) {
            return Err(invalid("invalid asset path"));
        }
        if let Some(p) = &self.pack {
            return Ok(p.entries.get(name).ok_or_else(absent)?.1);
        }
        let meta = self.root.join(name).metadata()?;
        if !meta.is_file() {
            return Err(invalid("not a regular file"));
        }
        Ok(meta.len())
    }
    pub fn has(&self, name: &str) -> bool {
        self.len(name).is_ok()
    }
    pub fn reader(&self, name: &str) -> io::Result<io::Take<File>> {
        let len = self.len(name)?;
        if let Some(p) = &self.pack {
            let mut file = File::open(&p.path)?;
            if file.metadata()?.len() != p.size {
                return Err(invalid("PAK size changed"));
            }
            file.seek(SeekFrom::Start(p.entries[name].0))?;
            return Ok(file.take(len));
        }
        Ok(File::open(self.root.join(name))?.take(len))
    }
    /// Independently owned, seekable resource slice. Font decoders cannot seek
    /// into the index or the following PAK entry; no shared file cursor/lock.
    pub fn stream(&self, name: &str) -> io::Result<AssetStream> {
        let len = self.len(name)?;
        let (mut file, start) = if let Some(pack) = &self.pack {
            let file = File::open(&pack.path)?;
            if file.metadata()?.len() != pack.size {
                return Err(invalid("PAK size changed"));
            }
            (file, pack.entries[name].0)
        } else {
            (File::open(self.root.join(name))?, 0)
        };
        file.seek(SeekFrom::Start(start))?;
        Ok(AssetStream {
            file,
            start,
            len,
            pos: 0,
        })
    }
    pub fn read(&self, name: &str, max: u64) -> io::Result<Vec<u8>> {
        let mut reader = self.reader(name)?;
        let len = reader.limit();
        if len > max {
            return Err(invalid("asset exceeds size limit"));
        }
        let mut bytes = Vec::with_capacity(len as usize);
        reader.read_to_end(&mut bytes)?;
        if bytes.len() as u64 != len {
            return Err(invalid("asset truncated"));
        }
        Ok(bytes)
    }
    #[cfg(feature = "frontend")]
    pub(crate) fn media_path(&self, name: &str) -> String {
        if self.packed() {
            format!("@tsipak/{name}")
        } else {
            self.root.join(name).to_string_lossy().into_owned()
        }
    }
    #[cfg(feature = "media")]
    pub(crate) fn media_pack(&self) -> Option<(&Path, u64)> {
        self.pack.as_ref().map(|p| (p.path.as_path(), p.size))
    }
}

// The Media value owns this immutable Data until after SDL_mixer and TTF close.
#[cfg(feature = "media")]
#[no_mangle]
unsafe extern "C" fn bg_pak_lookup(
    data: *const Data,
    name: *const std::ffi::c_char,
    start: *mut u64,
    len: *mut u64,
) -> i32 {
    let Ok(name) = std::ffi::CStr::from_ptr(name).to_str() else {
        return 0;
    };
    let Some(&(offset, size)) = (*data).pack.as_ref().and_then(|p| p.entries.get(name)) else {
        return 0;
    };
    *start = offset;
    *len = size;
    1
}

/// Offset-limited read/seek cursor. No write implementation and no extraction.
pub struct AssetStream {
    file: File,
    start: u64,
    len: u64,
    pos: u64,
}
impl AssetStream {
    pub fn len(&self) -> u64 {
        self.len
    }
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}
impl Read for AssetStream {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        let limit = bytes
            .len()
            .min((self.len - self.pos).min(usize::MAX as u64) as usize);
        if limit == 0 {
            return Ok(0);
        }
        let n = self.file.read(&mut bytes[..limit])?;
        if n == 0 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "asset truncated",
            ));
        }
        self.pos += n as u64;
        Ok(n)
    }
}
impl Seek for AssetStream {
    fn seek(&mut self, from: SeekFrom) -> io::Result<u64> {
        let next = match from {
            SeekFrom::Start(n) => Some(n),
            SeekFrom::Current(n) => self.pos.checked_add_signed(n),
            SeekFrom::End(n) => self.len.checked_add_signed(n),
        }
        .filter(|&n| n <= self.len)
        .ok_or_else(|| invalid("asset seek out of bounds"))?;
        self.file.seek(SeekFrom::Start(self.start + next))?;
        self.pos = next;
        Ok(next)
    }
}
