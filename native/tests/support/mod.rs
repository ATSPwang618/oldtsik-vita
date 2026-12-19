use std::{
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

pub fn fresh_saves(name: &str) -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path =
        std::env::temp_dir().join(format!("blueglass-{name}-{}-{stamp}", std::process::id()));
    std::fs::create_dir(&path).expect("new isolated save directory");
    path
}
