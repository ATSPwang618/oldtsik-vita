//! Read-only, budgeted asset manifest verification.
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    fs::File,
    io::{self, Read},
    path::Path,
};

const MANIFEST_LIMIT: u64 = 2 * 1024 * 1024;
const FILES_PER_STEP: usize = 12;
const BYTES_PER_STEP: usize = 256 * 1024;

#[derive(Deserialize)]
struct Manifest {
    version: u32,
    files: Vec<Entry>,
}
#[derive(Deserialize)]
struct Entry {
    path: String,
    bytes: u64,
    sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    Missing,
    Unreadable,
    Size,
    Checksum,
}
#[derive(Debug, Clone)]
pub struct Failure {
    pub path: String,
    pub problem: Problem,
}
struct Active {
    file: io::Take<File>,
    bytes: u64,
    hash: Sha256,
}
pub struct Audit {
    data: crate::pak::Data,
    entries: Vec<Entry>,
    pub checked: usize,
    pub failures: Vec<Failure>,
    active: Option<Active>,
    buffer: Box<[u8]>,
}

impl Audit {
    pub fn open(root: &Path) -> Result<Self, String> {
        let data = crate::pak::Data::open(root).map_err(|e| e.to_string())?;
        Self::with_data(data)
    }
    pub(crate) fn with_data(data: crate::pak::Data) -> Result<Self, String> {
        let bytes = data
            .read("assets.json", MANIFEST_LIMIT)
            .map_err(|e| format!("assets.json: {e}"))?;
        let manifest: Manifest =
            serde_json::from_slice(&bytes).map_err(|e| format!("assets.json: {e}"))?;
        if manifest.version != 1 || !(1..=8192).contains(&manifest.files.len()) {
            return Err("Invalid asset manifest version or entry count".into());
        }
        let mut paths = BTreeSet::new();
        for entry in &manifest.files {
            let valid = entry.path.len() <= 512
                && !entry.path.contains(['\\', ':'])
                && !entry.path.chars().any(char::is_control)
                && entry.path.split('/').all(|p| !matches!(p, "" | "." | ".."));
            if !valid || !paths.insert(entry.path.to_ascii_lowercase()) {
                return Err(format!("Unsafe or duplicate asset path: {}", entry.path));
            }
            if entry.sha256.len() != 64 || !entry.sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(format!("Invalid asset hash: {}", entry.path));
            }
        }
        Ok(Self {
            data,
            entries: manifest.files,
            checked: 0,
            failures: Vec::new(),
            active: None,
            buffer: vec![0; 64 * 1024].into_boxed_slice(),
        })
    }
    pub fn total(&self) -> usize {
        self.entries.len()
    }
    pub fn done(&self) -> bool {
        self.checked == self.total()
    }
    pub fn current(&self) -> Option<&str> {
        self.entries.get(self.checked).map(|e| e.path.as_str())
    }
    fn finish_file(&mut self, problem: Option<Problem>) {
        self.active = None;
        if let Some(problem) = problem {
            self.failures.push(Failure {
                path: self.entries[self.checked].path.clone(),
                problem,
            });
        }
        self.checked += 1;
    }
    pub fn step(&mut self) {
        let mut budget = BYTES_PER_STEP;
        let end = (self.checked + FILES_PER_STEP).min(self.total());
        while budget > 0 && self.checked < end {
            let entry = &self.entries[self.checked];
            if self.active.is_none() {
                let result = self.data.len(&entry.path);
                match result {
                    Ok(n) if n != entry.bytes => {
                        self.finish_file(Some(Problem::Size));
                        continue;
                    }
                    Ok(_) => {}
                    Err(e) => {
                        self.finish_file(Some(if e.kind() == io::ErrorKind::NotFound {
                            Problem::Missing
                        } else {
                            Problem::Unreadable
                        }));
                        continue;
                    }
                }
                match self.data.reader(&entry.path) {
                    Ok(file) => {
                        self.active = Some(Active {
                            file,
                            bytes: 0,
                            hash: Sha256::new(),
                        })
                    }
                    Err(e) => {
                        self.finish_file(Some(if e.kind() == io::ErrorKind::NotFound {
                            Problem::Missing
                        } else {
                            Problem::Unreadable
                        }));
                        continue;
                    }
                }
            }
            let active = self.active.as_mut().unwrap();
            let limit = self.buffer.len().min(budget);
            match active.file.read(&mut self.buffer[..limit]) {
                Ok(0) => {
                    let active = self.active.take().unwrap();
                    let problem = if active.bytes != entry.bytes {
                        Some(Problem::Size)
                    } else if !format!("{:x}", active.hash.finalize())
                        .eq_ignore_ascii_case(&entry.sha256)
                    {
                        Some(Problem::Checksum)
                    } else {
                        None
                    };
                    self.finish_file(problem);
                }
                Ok(n) => {
                    budget -= n;
                    active.bytes += n as u64;
                    if active.bytes > entry.bytes {
                        self.finish_file(Some(Problem::Size));
                    } else {
                        active.hash.update(&self.buffer[..n]);
                    }
                }
                Err(_) => self.finish_file(Some(Problem::Unreadable)),
            }
        }
    }
}

pub fn verify(root: &Path) -> Result<usize, String> {
    let mut audit = Audit::open(root)?;
    while !audit.done() {
        audit.step();
    }
    if let Some(f) = audit.failures.first() {
        Err(format!("{}: {:?}", f.path, f.problem))
    } else {
        Ok(audit.total())
    }
}
