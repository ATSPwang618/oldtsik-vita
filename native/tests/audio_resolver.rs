mod support;
use blueglass_native::audio;

#[test]
fn canonical_audio_ids_follow_reference_priority_for_all_format_subsets() {
    let root = support::fresh_saves("audio-resolution");
    std::fs::create_dir(root.join("audio")).unwrap();
    for mask in 0..16 {
        for (index, ext) in ["wav", "flac", "ogg", "mp3"].iter().enumerate() {
            let path = root.join(format!("audio/01.{ext}"));
            if mask & (1 << index) != 0 {
                std::fs::write(path, b"resolution fixture only").unwrap();
            } else if path.exists() {
                std::fs::remove_file(path).unwrap();
            }
        }
        let expected = ["wav", "flac", "ogg", "mp3"]
            .iter()
            .enumerate()
            .find(|(index, _)| mask & (1 << index) != 0)
            .map(|(_, ext)| root.join(format!("audio/01.{ext}")));
        assert_eq!(audio::resolve(&root, "01"), expected, "mask={mask}");
    }
}

#[test]
fn resolver_never_escapes_data_or_opens_directories_as_audio() {
    let root = support::fresh_saves("audio-resolution-paths");
    std::fs::create_dir_all(root.join("audio/01.wav")).unwrap();
    std::fs::write(root.join("audio/01.flac"), b"resolution fixture only").unwrap();
    assert_eq!(
        audio::resolve(&root, "01"),
        Some(root.join("audio/01.flac"))
    );
    for bad in [
        "../01", "/01", "a/b", "a\\b", "01.ogg", "a:b", "", ".", "..",
    ] {
        assert!(audio::resolve(&root, bad).is_none(), "unsafe ID: {bad}");
    }
}
