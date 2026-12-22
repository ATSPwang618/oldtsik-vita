//! Checked source-specific audio timing/state. Platform playback position is captured by the app.
pub fn fade_ms(seconds: f64) -> Result<u32, String> {
    if !seconds.is_finite() || !(0.0..=86400.0).contains(&seconds) {
        return Err("Invalid audio fade duration".into());
    }
    Ok((seconds * 1000.0).round() as u32)
}
pub fn validate(audio: &crate::vm::Audio) -> Result<(), String> {
    for (track, position) in [
        (&audio.music, audio.music_position),
        (&audio.ambient, audio.ambient_position),
    ] {
        if let Some(position) = position {
            if track.is_none() || !position.is_finite() || !(0.0..=86400.0).contains(&position) {
                return Err("Invalid saved audio position".into());
            }
        }
        if let Some(id) = track {
            if id.is_empty()
                || id.len() > 128
                || !id
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
            {
                return Err("Invalid saved audio asset ID".into());
            }
        }
    }
    if audio.music_fade_ms > 86400000 || audio.ambient_fade_ms > 86400000 {
        return Err("Invalid saved audio fade".into());
    }
    Ok(())
}

/// Match the original tsuki_bgm_path/tsuki_se_path priority for canonical IR IDs.
/// A preferred but undecodable file is diagnosed by playback, not silently skipped.
pub const EXTENSIONS: [&str; 4] = ["wav", "flac", "ogg", "mp3"];
fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}
#[cfg(feature = "frontend")]
pub(crate) fn resolve_data(data: &crate::pak::Data, id: &str) -> Option<String> {
    if !valid_id(id) {
        return None;
    }
    EXTENSIONS
        .iter()
        .map(|ext| format!("audio/{id}.{ext}"))
        .find(|path| data.has(path))
        .map(|path| data.media_path(&path))
}
pub fn resolve(root: &std::path::Path, id: &str) -> Option<std::path::PathBuf> {
    if !valid_id(id) {
        return None;
    }
    EXTENSIONS
        .iter()
        .map(|ext| root.join(format!("audio/{id}.{ext}")))
        .find(|path| path.is_file())
}
