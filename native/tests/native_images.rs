#![cfg(feature = "native-assets")]
use blueglass_native::{
    native_assets::{ImageCache, ImageFilter, ImageUpload},
    pak::Data,
    render2d::TextureId,
};
use std::{cell::RefCell, rc::Rc};
#[derive(Default)]
struct State {
    next: u32,
    uploads: Vec<(u32, u32, Vec<u8>)>,
    dropped: Vec<u32>,
    fail: bool,
}
struct Texture {
    id: u32,
    state: Rc<RefCell<State>>,
}
impl Drop for Texture {
    fn drop(&mut self) {
        self.state.borrow_mut().dropped.push(self.id);
    }
}
#[derive(Clone, Default)]
struct Upload(Rc<RefCell<State>>);
impl ImageUpload for Upload {
    type Texture = Texture;
    fn upload(&mut self, w: u32, h: u32, pixels: &[u8]) -> Result<Texture, String> {
        let mut s = self.0.borrow_mut();
        if s.fail {
            return Err("injected image upload failure".into());
        }
        s.next += 1;
        let id = s.next;
        s.uploads.push((w, h, pixels.to_vec()));
        Ok(Texture {
            id,
            state: self.0.clone(),
        })
    }
    fn id(t: &Texture) -> TextureId {
        TextureId(t.id)
    }
}
fn fixture() -> std::path::PathBuf {
    let p = std::env::temp_dir().join(format!(
        "oldtsik-image-cache-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&p).unwrap();
    for n in ["a.png", "b.png", "c.png"] {
        std::fs::write(p.join(n), include_bytes!("fixtures/native-pixel.png")).unwrap();
    }
    p
}
#[test]
fn images_are_cached_and_pinned_until_the_frame_is_released() {
    let root = fixture();
    let upload = Upload::default();
    let state = upload.0.clone();
    let mut cache = ImageCache::new(Data::open(&root).unwrap(), upload, 8192).unwrap();
    {
        let mut frame = cache.frame();
        let a = frame.get("a.png", ImageFilter::default()).unwrap();
        let b = frame.get("b.png", ImageFilter::default()).unwrap();
        assert_ne!(a.id, b.id);
        assert_eq!(a.size, (2, 2));
        assert_eq!(frame.get("a.png", ImageFilter::default()).unwrap().id, a.id);
        assert!(frame.get("c.png", ImageFilter::default()).is_err());
        assert!(state.borrow().dropped.is_empty());
        assert_eq!(frame.statistics().resident_bytes, 8192);
    }
    {
        let mut frame = cache.frame();
        frame.get("c.png", ImageFilter::default()).unwrap();
        assert_eq!(frame.statistics().evictions, 1);
        assert_eq!(frame.statistics().entries, 2);
    }
    assert_eq!(state.borrow().uploads.len(), 3);
    assert_eq!(state.borrow().dropped.len(), 1);
    drop(cache);
    assert_eq!(state.borrow().dropped.len(), 3);
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn filters_have_distinct_keys_apply_before_upload_and_keep_alpha() {
    let root = fixture();
    let upload = Upload::default();
    let state = upload.0.clone();
    let mut cache = ImageCache::new(Data::open(&root).unwrap(), upload, 16384).unwrap();
    let normal;
    let tinted;
    {
        let mut frame = cache.frame();
        normal = frame.get("a.png", ImageFilter::default()).unwrap();
        tinted = frame
            .get(
                "a.png",
                ImageFilter {
                    ambient: [128, 255, 255],
                    mono: Some([255, 128, 0]),
                },
            )
            .unwrap();
        assert_ne!(normal.id, tinted.id);
        assert_eq!(normal.size, tinted.size);
        let s = state.borrow();
        let p = &s.uploads[1].2;
        assert_eq!(&p[..4], &[38, 19, 0, 255]);
        assert_eq!(p[7], 128);
        assert_eq!(p[15], 0);
    }
    {
        let mut frame = cache.frame();
        assert_eq!(
            frame.get("a.png", ImageFilter::default()).unwrap().id,
            normal.id
        );
        assert_eq!(
            frame
                .get(
                    "a.png",
                    ImageFilter {
                        ambient: [128, 255, 255],
                        mono: Some([255, 128, 0])
                    }
                )
                .unwrap()
                .id,
            tinted.id
        );
    }
    assert_eq!(state.borrow().uploads.len(), 2);
    drop(cache);
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn invalid_paths_decode_and_upload_failures_do_not_become_resident() {
    let root = fixture();
    std::fs::write(root.join("broken.png"), b"invalid png").unwrap();
    let upload = Upload::default();
    let state = upload.0.clone();
    let mut cache = ImageCache::new(Data::open(&root).unwrap(), upload, 4096).unwrap();
    {
        let mut frame = cache.frame();
        for name in [
            "../a.png",
            "saves/slot-001.png",
            "missing.png",
            "broken.png",
        ] {
            assert!(frame.get(name, ImageFilter::default()).is_err());
        }
        assert_eq!(frame.statistics().entries, 0);
    }
    state.borrow_mut().fail = true;
    {
        assert!(cache.frame().get("a.png", ImageFilter::default()).is_err());
    }
    assert_eq!(cache.statistics().entries, 0);
    state.borrow_mut().fail = false;
    {
        cache.frame().get("a.png", ImageFilter::default()).unwrap();
    }
    assert_eq!(cache.statistics().entries, 1);
    assert_eq!(state.borrow().uploads.len(), 1);
    drop(cache);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn images_decode_directly_from_pak_without_extraction() {
    let root = fixture();
    let bytes = include_bytes!("fixtures/native-pixel.png");
    let name = "gui/title.png";
    let index_len = 18 + name.len();
    let offset = 16 + index_len as u64;
    let mut pack = b"TSIPAK01".to_vec();
    pack.extend(1u32.to_le_bytes());
    pack.extend((index_len as u32).to_le_bytes());
    pack.extend(offset.to_le_bytes());
    pack.extend((bytes.len() as u64).to_le_bytes());
    pack.extend((name.len() as u16).to_le_bytes());
    pack.extend(name.as_bytes());
    pack.extend(bytes);
    std::fs::write(root.join(blueglass_native::pak::NAME), pack).unwrap();
    let upload = Upload::default();
    let state = upload.0.clone();
    let mut cache = ImageCache::new(Data::open(&root).unwrap(), upload, 4096).unwrap();
    {
        let view = cache.frame().get(name, ImageFilter::default()).unwrap();
        assert_eq!(view.size, (2, 2));
        assert_eq!(
            cache
                .frame()
                .get("@tsipak/gui/title.png", ImageFilter::default())
                .unwrap()
                .id,
            view.id
        );
    }
    assert!(!root.join("gui").exists());
    assert_eq!(state.borrow().uploads.len(), 1);
    drop(cache);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn old_media_paths_map_to_one_cache_entry_without_allowing_external_paths() {
    let root = fixture();
    let mut cache = ImageCache::new(Data::open(&root).unwrap(), Upload::default(), 4096).unwrap();
    {
        let mut frame = cache.frame();
        let a = frame.get("a.png", ImageFilter::default()).unwrap();
        let abs = root.join("a.png");
        assert_eq!(
            frame
                .get(abs.to_str().unwrap(), ImageFilter::default())
                .unwrap()
                .id,
            a.id
        );
        assert!(frame.get("@tsipak/a.png", ImageFilter::default()).is_err());
        assert!(frame
            .get(
                root.join("../outside.png").to_str().unwrap(),
                ImageFilter::default()
            )
            .is_err());
    }
    drop(cache);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn project_and_generated_ui_images_are_cached_unfiltered_without_game_files() {
    use blueglass_native::native_assets::BuiltinImage;
    let root = fixture();
    let upload = Upload::default();
    let state = upload.0.clone();
    let mut cache = ImageCache::new(Data::open(&root).unwrap(), upload, 256 * 1024).unwrap();
    {
        let mut frame = cache.frame();
        let veil = frame.builtin(BuiltinImage::ReadingVeil).unwrap();
        assert_eq!(veil.size, (4, 544));
        let record = frame.builtin(BuiltinImage::Record).unwrap();
        assert_eq!(record.size, (153, 153));
        let buttons = frame.builtin(BuiltinImage::Buttons).unwrap();
        assert_eq!(buttons.size, (432, 24));
        assert_eq!(
            frame.builtin(BuiltinImage::ReadingVeil).unwrap().id,
            veil.id
        );
        assert_eq!(frame.statistics().uploads, 3);
        let s = state.borrow();
        let veil = &s.uploads[0].2;
        assert_eq!(veil[3], 189);
        assert_eq!(veil[(92 * 4) * 4 + 3], 255);
        assert_eq!(veil[(543 * 4) * 4 + 3], 26);
        let record = &s.uploads[1].2;
        assert_eq!(
            &record[(76 * 153 + 76) * 4..(76 * 153 + 76) * 4 + 4],
            &[10, 21, 38, 255]
        );
        assert_eq!(record[76 * 4 + 3], 0);
    }
    assert!(cache
        .frame()
        .optional("gui/remake-wait-cursor.png", ImageFilter::default())
        .unwrap()
        .is_none());
    drop(cache);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn auxiliary_roots_only_allow_project_logos_and_exact_save_thumbnail_names() {
    let root = fixture();
    let project = root.join("project");
    let saves = root.join("isolated-saves");
    std::fs::create_dir_all(project.join("thanks")).unwrap();
    std::fs::create_dir(&saves).unwrap();
    let png = include_bytes!("fixtures/native-pixel.png");
    std::fs::write(project.join("thanks/logo-1.png"), png).unwrap();
    std::fs::write(saves.join("slot-001.png"), png).unwrap();
    std::fs::write(saves.join("anything.png"), png).unwrap();
    let mut cache = ImageCache::new(Data::open(&root).unwrap(), Upload::default(), 16384)
        .unwrap()
        .with_auxiliary_roots(Some(&project), Some(&saves))
        .unwrap();
    {
        let mut f = cache.frame();
        let logo = f
            .get("app0:thanks/logo-1.png", ImageFilter::default())
            .unwrap();
        let thumb = f
            .get(
                saves.join("slot-001.png").to_str().unwrap(),
                ImageFilter::default(),
            )
            .unwrap();
        assert_ne!(logo.id, thumb.id);
        assert!(f
            .get("app0:thanks/../secret.png", ImageFilter::default())
            .is_err());
        assert!(f
            .get("app0:thanks/not-logo.png", ImageFilter::default())
            .is_err());
        assert!(f
            .get(
                saves.join("anything.png").to_str().unwrap(),
                ImageFilter::default()
            )
            .is_err());
        assert!(f
            .get(
                saves.join("../a.png").to_str().unwrap(),
                ImageFilter::default()
            )
            .is_err());
    }
    drop(cache);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn rewritten_isolated_save_thumbnail_never_reuses_the_previous_texture() {
    let root = fixture();
    let saves = root.join("isolated-saves");
    std::fs::create_dir(&saves).unwrap();
    let path = saves.join("slot-001.png");
    std::fs::write(&path, include_bytes!("fixtures/native-pixel.png")).unwrap();
    let mut cache = ImageCache::new(Data::open(&root).unwrap(), Upload::default(), 8192)
        .unwrap()
        .with_auxiliary_roots(None, Some(&saves))
        .unwrap();
    let before;
    {
        before = cache
            .frame()
            .get(path.to_str().unwrap(), ImageFilter::default())
            .unwrap()
            .id;
    }
    let mut bytes = include_bytes!("fixtures/native-pixel.png").to_vec();
    bytes.extend(b"new isolated thumbnail version");
    std::fs::write(&path, bytes).unwrap();
    {
        let mut f = cache.frame();
        let after = f
            .get(path.to_str().unwrap(), ImageFilter::default())
            .unwrap();
        assert_ne!(before, after.id);
        assert_eq!(
            f.get(path.to_str().unwrap(), ImageFilter::default())
                .unwrap()
                .id,
            after.id
        );
    }
    drop(cache);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn explicit_thumbnail_invalidation_handles_same_metadata_timestamp() {
    let root = fixture();
    let saves = root.join("isolated-saves");
    std::fs::create_dir(&saves).unwrap();
    let file = saves.join("slot-001.png");
    std::fs::write(&file, include_bytes!("fixtures/native-pixel.png")).unwrap();
    let mut cache = ImageCache::new(Data::open(&root).unwrap(), Upload::default(), 8192)
        .unwrap()
        .with_auxiliary_roots(None, Some(&saves))
        .unwrap();
    let first = cache
        .frame()
        .get(file.to_str().unwrap(), ImageFilter::default())
        .unwrap()
        .id;
    cache.invalidate_thumbnails();
    let next = cache
        .frame()
        .get(file.to_str().unwrap(), ImageFilter::default())
        .unwrap()
        .id;
    assert_ne!(first, next);
    drop(cache);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn changing_auxiliary_roots_never_reuses_old_project_textures() {
    let root = fixture();
    let a = root.join("project-a");
    let b = root.join("project-b");
    for p in [&a, &b] {
        std::fs::create_dir_all(p.join("thanks")).unwrap();
    }
    std::fs::write(
        a.join("thanks/logo-1.png"),
        include_bytes!("fixtures/native-pixel.png"),
    )
    .unwrap();
    let mut cache = ImageCache::new(Data::open(&root).unwrap(), Upload::default(), 8192)
        .unwrap()
        .with_auxiliary_roots(Some(&a), None)
        .unwrap();
    {
        cache
            .frame()
            .get("app0:thanks/logo-1.png", ImageFilter::default())
            .unwrap();
    }
    let mut cache = cache.with_auxiliary_roots(Some(&b), None).unwrap();
    assert!(cache
        .frame()
        .get("app0:thanks/logo-1.png", ImageFilter::default())
        .is_err());
    drop(cache);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn cloud_backgrounds_are_builtin_bounded_and_cached_without_player_data() {
    let root = fixture();
    let mut cache = ImageCache::new(
        Data::open(&root).unwrap(),
        Upload::default(),
        2 * 1024 * 1024,
    )
    .unwrap();
    let mut ids = Vec::new();
    for key in ["@sky/1", "@sky/2", "@sky/3", "@sky/light"] {
        let image = cache.frame().get(key, ImageFilter::default()).unwrap();
        assert_eq!(image.size, (480, 272));
        assert!(!ids.contains(&image.id));
        ids.push(image.id);
        assert_eq!(
            cache.frame().get(key, ImageFilter::default()).unwrap().id,
            image.id
        );
    }
    assert_eq!(cache.statistics().loads, 4);
    assert_eq!(cache.statistics().evictions, 0);
    assert!(cache
        .frame()
        .get("@sky/../1", ImageFilter::default())
        .is_err());
    std::fs::remove_dir_all(root).unwrap();
}
