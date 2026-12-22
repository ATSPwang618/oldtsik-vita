use crate::{ir::Program, vm::RunState};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;
#[cfg(feature = "frontend")]
use std::{
    fs::File,
    io::{self, Read},
};

const MAX_SAVE_BYTES: u64 = 16 * 1024 * 1024;

#[cfg(feature = "frontend")]
pub(crate) fn read_bounded(path: &Path) -> io::Result<Vec<u8>> {
    let file = File::open(path)?;
    let meta = file.metadata()?;
    if !meta.is_file() || meta.len() > MAX_SAVE_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Invalid save file or size limit exceeded",
        ));
    }
    let mut bytes = Vec::new();
    file.take(MAX_SAVE_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_SAVE_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Save exceeds size limit",
        ));
    }
    Ok(bytes)
}

#[cfg(feature = "frontend")]
pub(crate) fn read_slot(p: &Program, path: &Path) -> Result<Saved, String> {
    let bytes = read_bounded(path).map_err(|e| e.to_string())?;
    decode(p, &bytes)
}
#[derive(Serialize, Deserialize, Debug)]
pub struct Saved {
    pub version: u32,
    pub source_id: String,
    pub chapter: String,
    pub timestamp: u64,
    pub state: RunState,
    #[serde(default)]
    pub reading: Option<ReadingState>,
    #[serde(default)]
    pub history: std::collections::VecDeque<RunState>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReadingState {
    pub cursor: Option<crate::text::Cursor>,
    pub interaction: Option<crate::vm::Event>,
    pub remaining_ms: u32,
    pub display_page: usize,
}
#[derive(Serialize, Deserialize)]
struct Envelope {
    version: u32,
    sha256: String,
    payload: String,
}
pub fn encode(p: &Program, state: &RunState, chapter: &str) -> Result<Vec<u8>, String> {
    encode_with_history(p, state, &std::collections::VecDeque::new(), chapter)
}
pub fn encode_with_history(
    p: &Program,
    state: &RunState,
    history: &std::collections::VecDeque<RunState>,
    chapter: &str,
) -> Result<Vec<u8>, String> {
    encode_session(p, state, history, chapter, None)
}
pub fn encode_session(
    p: &Program,
    state: &RunState,
    history: &std::collections::VecDeque<RunState>,
    chapter: &str,
    reading: Option<ReadingState>,
) -> Result<Vec<u8>, String> {
    let saved = Saved {
        version: 1,
        source_id: p.source_id.clone(),
        chapter: chapter.into(),
        timestamp: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_secs(),
        state: state.clone(),
        reading,
        history: history
            .iter()
            .rev()
            .take(64)
            .cloned()
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect(),
    };
    let payload = serde_json::to_string(&saved).map_err(|e| e.to_string())?;
    let sha256 = format!("{:x}", Sha256::digest(payload.as_bytes()));
    serde_json::to_vec(&Envelope {
        version: 1,
        sha256,
        payload,
    })
    .map_err(|e| e.to_string())
}
pub fn decode(p: &Program, bytes: &[u8]) -> Result<Saved, String> {
    if bytes.len() as u64 > MAX_SAVE_BYTES {
        return Err("Save exceeds size limit".into());
    }
    let e: Envelope = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    if e.version != 1 || e.sha256 != format!("{:x}", Sha256::digest(e.payload.as_bytes())) {
        return Err("Save checksum/version mismatch".into());
    }
    let save: Saved = serde_json::from_str(&e.payload).map_err(|e| e.to_string())?;
    if save.version != 1 || save.source_id != p.source_id {
        return Err("Save belongs to another program/version".into());
    }
    validate_state(p, &save.state)?;
    if save.history.len() > 64 {
        return Err("Saved history limit".into());
    }
    for (index, state) in save.history.iter().enumerate() {
        validate_state(p, state).map_err(|error| format!("Rollback state {index}: {error}"))?;
    }
    if let Some(reading) = &save.reading {
        if reading.display_page > 10000 || reading.remaining_ms > 24 * 60 * 60 * 1000 {
            return Err("Invalid saved reading position/timer".into());
        }
        if let Some(cursor) = &reading.cursor {
            cursor.validate_for(save.state.page.last().ok_or("Cursor without dialogue")?)?;
        }
        if let Some(crate::vm::Event::Wait(Some(seconds))) = &reading.interaction {
            if !seconds.is_finite() || *seconds < 0.0 {
                return Err("Invalid saved pause".into());
            }
        }
    }
    Ok(save)
}
fn validate_state(p: &Program, state: &RunState) -> Result<(), String> {
    if state.pc >= p.ops.len()
        || state.stack.len() > 256
        || state.stack.iter().any(|pc| *pc >= p.ops.len())
    {
        return Err("Invalid saved execution state".into());
    }
    if let Some(id) = state.pending_choice {
        if !matches!(
            p.ops.get(id).map(|ins| &ins.op),
            Some(crate::ir::Op::Choice { .. })
        ) {
            return Err("Invalid saved choice".into());
        }
    }
    for paragraph in &state.page {
        for run in crate::text::parse(paragraph)? {
            match run {
                crate::text::Run::Space(px) if !(0..=4096).contains(&px) => {
                    return Err("Invalid saved text spacing".into())
                }
                crate::text::Run::Wait(Some(seconds))
                    if !seconds.is_finite() || !(0.0..=86400.0).contains(&seconds) =>
                {
                    return Err("Invalid saved text wait".into())
                }
                _ => (),
            }
        }
    }
    crate::audio::validate(&state.audio)
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = path.parent().ok_or("Save parent missing")?;
    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let temp = path.with_extension("tmp");
    use std::io::Write;
    let mut f = std::fs::File::create(&temp).map_err(|e| e.to_string())?;
    f.write_all(bytes).map_err(|e| e.to_string())?;
    f.sync_all().map_err(|e| e.to_string())?;
    drop(f);
    std::fs::rename(temp, path).map_err(|e| e.to_string())
}

#[derive(Serialize, Deserialize)]
struct Document<T> {
    version: u32,
    source_id: String,
    value: T,
}
pub fn encode_document<T: Serialize>(source: &str, value: &T) -> Result<Vec<u8>, String> {
    let payload = serde_json::to_string(&Document {
        version: 1,
        source_id: source.to_owned(),
        value,
    })
    .map_err(|e| e.to_string())?;
    let sha256 = format!("{:x}", Sha256::digest(payload.as_bytes()));
    serde_json::to_vec(&Envelope {
        version: 1,
        sha256,
        payload,
    })
    .map_err(|e| e.to_string())
}
pub fn decode_document<T: serde::de::DeserializeOwned>(
    source: &str,
    bytes: &[u8],
) -> Result<T, String> {
    if bytes.len() as u64 > MAX_SAVE_BYTES {
        return Err("Document size limit".into());
    }
    let envelope: Envelope = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    if envelope.version != 1
        || envelope.sha256 != format!("{:x}", Sha256::digest(envelope.payload.as_bytes()))
    {
        return Err("Document checksum/version mismatch".into());
    }
    let document: Document<T> =
        serde_json::from_str(&envelope.payload).map_err(|e| e.to_string())?;
    if document.version != 1 || document.source_id != source {
        return Err("Document source/version mismatch".into());
    }
    Ok(document.value)
}
