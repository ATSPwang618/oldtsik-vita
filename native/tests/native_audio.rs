#![cfg(feature = "native-audio")]
use blueglass_native::{native_audio::Decoder, pak::Data};
mod support;
fn wave(rate: u32, frames: usize) -> Vec<u8> {
    let mut bytes = b"RIFF".to_vec();
    bytes.extend((36 + frames as u32 * 4).to_le_bytes());
    bytes.extend(b"WAVEfmt ");
    bytes.extend(16u32.to_le_bytes());
    bytes.extend(1u16.to_le_bytes());
    bytes.extend(2u16.to_le_bytes());
    bytes.extend(rate.to_le_bytes());
    bytes.extend((rate * 4).to_le_bytes());
    bytes.extend(4u16.to_le_bytes());
    bytes.extend(16u16.to_le_bytes());
    bytes.extend(b"data");
    bytes.extend((frames as u32 * 4).to_le_bytes());
    for n in 0..frames {
        let sample = ((n as i32 * 97) % 20000 - 10000) as i16;
        bytes.extend(sample.to_le_bytes());
        bytes.extend((-sample).to_le_bytes());
    }
    bytes
}
fn fixture() -> (std::path::PathBuf, Data) {
    let root = support::fresh_saves("native-audio-assets");
    std::fs::create_dir(root.join("audio")).unwrap();
    std::fs::write(root.join("audio/08.wav"), wave(48000, 12000)).unwrap();
    let data = Data::open(&root).unwrap();
    (root, data)
}
#[test]
fn actual_stream_decoder_reads_stereo_samples_and_seeks_without_whole_file_pcm_copy() {
    let (root, data) = fixture();
    let mut decoder = Decoder::open(&data, "audio/08.wav").unwrap();
    assert_eq!(decoder.sample_rate(), 48000);
    assert!((decoder.duration().unwrap() - 0.25).abs() < 0.001);
    let a = decoder.next_frame().unwrap().unwrap();
    assert!((a[0] - (-10000.0 / 32768.0)).abs() < 0.0001);
    assert!((a[0] + a[1]).abs() < 0.0001);
    decoder.seek(0.125).unwrap();
    let a = decoder.next_frame().unwrap().unwrap();
    let expected = ((6000 * 97) % 20000 - 10000) as f32 / 32768.0;
    assert!(
        (a[0] - expected).abs() < 0.0001,
        "seek must discard pre-target samples: {a:?} vs {expected}"
    );
    decoder.seek(0.0).unwrap();
    let mut count = 0;
    while decoder.next_frame().unwrap().is_some() {
        count += 1;
    }
    assert_eq!(count, 12000);
    assert!(decoder.buffered_samples() <= 65536 * 2);
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn decoder_rejects_bad_or_non_namespace_sources_and_invalid_seek() {
    let (root, data) = fixture();
    std::fs::write(root.join("audio/bad.wav"), b"not audio").unwrap();
    assert!(Decoder::open(&data, "audio/bad.wav").is_err());
    assert!(Decoder::open(&data, "../08.wav").is_err());
    let mut d = Decoder::open(&data, "audio/08.wav").unwrap();
    for n in [-1.0, f64::NAN, f64::INFINITY] {
        assert!(d.seek(n).is_err());
    }
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
#[ignore = "synthetic ffmpeg files supplied by tools/test-native-audio.sh; no game data"]
fn all_four_real_codecs_decode_seek_and_stay_inside_pak_entry() {
    let root = std::env::var_os("BG_NATIVE_AUDIO_FIXTURE")
        .map(std::path::PathBuf::from)
        .unwrap();
    let data = Data::open(&root).unwrap();
    assert!(data.packed());
    for ext in ["wav", "flac", "ogg", "mp3"] {
        let mut d = Decoder::open(&data, &format!("@tsipak/audio/tone.{ext}")).unwrap();
        let mut frames = 0i32;
        let mut peak = 0.0f32;
        let mut reference = Vec::new();
        while let Some(frame) = d.next_frame().unwrap() {
            if (6000..6128).contains(&frames) {
                reference.push(frame);
            }
            frames += 1;
            peak = peak.max(frame[0].abs());
        }
        assert_eq!(frames, 12000, "{ext}: exact synthetic gapless frame count");
        assert!(peak > 0.05 && peak < 0.3, "{ext} peak={peak}");
        d.seek(0.125).unwrap();
        let mut seek_error = 0.0f32;
        for expected in reference {
            let actual = d.next_frame().unwrap().expect("seek sample");
            for c in 0..2 {
                seek_error = seek_error.max((actual[c] - expected[c]).abs());
            }
        }
        assert!(seek_error < 0.003, "{ext} seek waveform error={seek_error}");
        assert!(d.buffered_samples() <= 131072);
        println!("NATIVE CODEC {ext} frames={frames} peak={peak} seek PASS");
    }
}

#[test]
fn mixer_owns_independent_music_ambient_and_four_sfx_and_focus_preserves_pause() {
    use blueglass_native::native_audio::{Loop, Mixer};
    let (root, data) = fixture();
    let mut mixer = Mixer::default();
    mixer
        .play_loop(
            Loop::Music,
            "music08".into(),
            Decoder::open(&data, "audio/08.wav").unwrap(),
            0,
        )
        .unwrap();
    mixer
        .play_loop(
            Loop::Ambient,
            "rain".into(),
            Decoder::open(&data, "audio/08.wav").unwrap(),
            0,
        )
        .unwrap();
    mixer
        .effect(Decoder::open(&data, "audio/08.wav").unwrap())
        .unwrap();
    let mut samples = [0i16; 1024];
    mixer.render(&mut samples).unwrap();
    let initial = mixer.snapshot();
    assert!(initial.music.active && initial.ambient.active);
    assert_eq!(initial.effects, 1);
    assert!(samples.iter().any(|n| *n != 0));
    mixer.control(2, 0.0).unwrap();
    let paused = mixer.snapshot().music.position;
    mixer.focus(false);
    mixer.render(&mut samples).unwrap();
    assert!(samples.iter().all(|n| *n == 0));
    mixer.focus(true);
    mixer.render(&mut samples).unwrap();
    let resumed = mixer.snapshot();
    assert!(resumed.music.paused);
    assert!(!resumed.ambient.paused);
    assert_eq!(resumed.music.position, paused);
    assert!(resumed.ambient.position > initial.ambient.position);
    mixer.control(5, 0.0).unwrap();
    assert_eq!(mixer.snapshot().effects, 0);
    assert!(mixer.snapshot().ambient.active);
    mixer.pause_ambient(true);
    let ambient = mixer.snapshot().ambient.position;
    mixer.render(&mut samples).unwrap();
    assert_eq!(mixer.snapshot().ambient.position, ambient);
    mixer.control(3, 0.0).unwrap();
    mixer.render(&mut samples).unwrap();
    assert!(mixer.snapshot().music.position > paused);
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn mixer_fades_loop_seek_mute_saturation_and_failed_replacement_are_explicit() {
    use blueglass_native::native_audio::{Loop, Mixer};
    let (root, data) = fixture();
    let mut mixer = Mixer::default();
    mixer
        .play_loop(
            Loop::Music,
            "08".into(),
            Decoder::open(&data, "audio/08.wav").unwrap(),
            10,
        )
        .unwrap();
    let mut one = [0i16; 2];
    mixer.render(&mut one).unwrap();
    assert_eq!(one, [0, 0]);
    let mut block = [0i16; 1024];
    for _ in 0..30 {
        mixer.render(&mut block).unwrap();
    }
    assert!(mixer.snapshot().music.active);
    assert!(mixer.snapshot().music.position < 0.25);
    mixer.seek(Loop::Music, 0.125).unwrap();
    assert!((mixer.snapshot().music.position - 0.125).abs() < 0.0001);
    mixer.control(0, 0.0).unwrap();
    mixer.render(&mut block).unwrap();
    assert!(block.iter().all(|n| *n == 0));
    assert!(mixer.control(0, f64::NAN).is_err());
    assert!(mixer.control(9, 0.0).is_err());
    assert!(mixer.seek(Loop::Ambient, 0.0).is_err());
    mixer.stop_loop(Loop::Music, 10).unwrap();
    assert!(mixer.snapshot().music.path.is_none());
    for _ in 0..3 {
        mixer.render(&mut block).unwrap();
    }
    assert!(!mixer.snapshot().music.active);
    for _ in 0..8 {
        mixer
            .effect(Decoder::open(&data, "audio/08.wav").unwrap())
            .unwrap();
    }
    assert_eq!(mixer.snapshot().effects, 4);
    for _ in 0..30 {
        mixer.render(&mut block).unwrap();
    }
    assert_eq!(mixer.snapshot().effects, 0);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn audio_worker_routes_commands_outputs_real_pcm_and_joins_before_returning() {
    use blueglass_native::native_audio::{Audio, Output};
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc, Mutex,
    };
    struct Sink {
        seen: Arc<Mutex<Vec<i16>>>,
        closed: Arc<AtomicUsize>,
    }
    impl Output for Sink {
        fn write(&mut self, pcm: &[i16]) -> Result<(), String> {
            assert_eq!(
                (pcm.as_ptr() as usize) % 64,
                0,
                "worker output block must stay64-byte aligned"
            );
            let mut seen = self.seen.lock().unwrap();
            if seen.len() < 8192 && pcm.iter().any(|n| *n != 0) {
                seen.extend_from_slice(pcm);
            }
            drop(seen);
            std::thread::sleep(std::time::Duration::from_millis(1));
            Ok(())
        }
    }
    impl Drop for Sink {
        fn drop(&mut self) {
            self.closed.fetch_add(1, Ordering::SeqCst);
        }
    }
    let (root, data) = fixture();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let closed = Arc::new(AtomicUsize::new(0));
    let (a, b) = (seen.clone(), closed.clone());
    let mut audio = Audio::start(data, move || Ok(Box::new(Sink { seen: a, closed: b }))).unwrap();
    audio.music("audio/08.wav", 0).unwrap();
    audio.ambient("audio/08.wav", 0).unwrap();
    audio.effect("audio/08.wav").unwrap();
    std::thread::sleep(std::time::Duration::from_millis(10));
    assert!(audio.snapshot().unwrap().music.active);
    assert!(audio.snapshot().unwrap().ambient.active);
    assert!(audio.music("audio/missing.wav", 0).is_err());
    assert!(
        audio.snapshot().unwrap().music.active,
        "bad replacement must preserve current music"
    );
    audio.seek_music(0.1).unwrap();
    audio.control(2, 0.0).unwrap();
    assert!(audio.snapshot().unwrap().music.paused);
    audio.focus(false).unwrap();
    audio.focus(true).unwrap();
    assert!(audio.snapshot().unwrap().music.paused);
    audio.music("", 0).unwrap();
    assert!(audio.snapshot().unwrap().music.path.is_none());
    assert!(seen.lock().unwrap().iter().any(|n| *n != 0));
    audio.stop().unwrap();
    assert_eq!(closed.load(Ordering::SeqCst), 1);
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn output_init_failure_and_background_output_error_are_not_silent() {
    use blueglass_native::native_audio::{Audio, Output};
    let (root, data) = fixture();
    assert!(Audio::start(data.clone(), || Err("audio port unavailable".into())).is_err());
    struct Broken;
    impl Output for Broken {
        fn write(&mut self, _: &[i16]) -> Result<(), String> {
            Err("audio output failed".into())
        }
    }
    let mut audio = Audio::start(data, || Ok(Box::new(Broken))).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(5));
    assert!(audio
        .check_error()
        .unwrap_err()
        .contains("audio output failed"));
    assert!(audio.music("audio/08.wav", 0).is_err());
    let _ = audio.stop();
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn resampler_has_exact_duration_at_24k_and_single_sample_sfx_is_not_duplicated() {
    use blueglass_native::native_audio::Mixer;
    let (root, data) = fixture();
    std::fs::write(root.join("audio/one.wav"), wave(48000, 1)).unwrap();
    std::fs::write(root.join("audio/half.wav"), wave(24000, 2400)).unwrap();
    let mut mixer = Mixer::default();
    mixer
        .effect(Decoder::open(&data, "audio/one.wav").unwrap())
        .unwrap();
    mixer.render(&mut [0i16; 2]).unwrap();
    assert_eq!(
        mixer.snapshot().effects,
        0,
        "one input frame must yield one output frame at equal rates"
    );
    mixer
        .effect(Decoder::open(&data, "audio/half.wav").unwrap())
        .unwrap();
    for _ in 0..4799 {
        mixer.render(&mut [0i16; 2]).unwrap();
    }
    assert_eq!(mixer.snapshot().effects, 1);
    mixer.render(&mut [0i16; 2]).unwrap();
    assert_eq!(mixer.snapshot().effects, 0);
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn failed_two_loop_restore_is_atomic_and_same_track_keeps_playback_position() {
    use blueglass_native::native_audio::{Loop, Mixer};
    let (root, data) = fixture();
    std::fs::write(root.join("audio/empty.wav"), wave(48000, 0)).unwrap();
    let mut mixer = Mixer::default();
    mixer
        .play_loop(
            Loop::Music,
            "08".into(),
            Decoder::open(&data, "audio/08.wav").unwrap(),
            0,
        )
        .unwrap();
    mixer.render(&mut [0i16; 1024]).unwrap();
    let before = mixer.snapshot().music.position;
    mixer
        .play_loop(
            Loop::Music,
            "08".into(),
            Decoder::open(&data, "audio/08.wav").unwrap(),
            0,
        )
        .unwrap();
    assert_eq!(mixer.snapshot().music.position, before);
    let bad = Decoder::open(&data, "audio/empty.wav");
    if let Ok(empty) = bad {
        assert!(mixer
            .restore(
                Some(("new".into(), Decoder::open(&data, "audio/08.wav").unwrap())),
                Some(("empty".into(), empty)),
                None,
                None
            )
            .is_err());
    }
    assert!(mixer
        .restore(
            Some(("new".into(), Decoder::open(&data, "audio/08.wav").unwrap())),
            None,
            Some(f64::NAN),
            None
        )
        .is_err());
    assert_eq!(mixer.snapshot().music.path.as_deref(), Some("08"));
    assert_eq!(mixer.snapshot().music.position, before);
    std::fs::remove_dir_all(root).unwrap();
}
#[path = "support/native_raster.rs"]
#[allow(dead_code)]
mod native_raster;
#[path = "support/native_system.rs"]
#[allow(dead_code)]
mod native_system;
#[test]
#[ignore = "read-only real player PAK, CPU graphics and fake hardware output; isolated saves, NOT audible Vita acceptance"]
fn actual_app_uses_native_bgm08_and_controls_through_full_native_services() {
    use blueglass_native::{
        app::App,
        native_assets::{Fonts, ImageCache, LiveReplay, Painter, TextCache},
        native_audio::{Audio, NativeMultimedia, Output, Video},
        platform::{native::Graphics, runtime::NativeServices, Media},
    };
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    };
    struct TestVideo;
    impl Video for TestVideo {
        fn check_error(&self) -> Result<(), String> {
            Ok(())
        }
        fn frame(&mut self, _: i32, _: &mut dyn Graphics) -> Result<bool, String> {
            Ok(false)
        }
        fn stop(&mut self) -> Result<(), String> {
            Ok(())
        }
    }
    struct Sink(Arc<AtomicUsize>);
    impl Output for Sink {
        fn write(&mut self, pcm: &[i16]) -> Result<(), String> {
            if pcm.iter().any(|n| *n != 0) {
                self.0.fetch_add(1, Ordering::SeqCst);
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
            Ok(())
        }
    }
    let root = std::env::var_os("BG_NATIVE_ASSET_ROOT")
        .map(std::path::PathBuf::from)
        .unwrap();
    let saves = support::fresh_saves("actual-app-native-audio");
    let seen = Arc::new(AtomicUsize::new(0));
    let observe = seen.clone();
    let save_root = saves.clone();
    let mut app = App::open_with_media(root, saves, true, move |data| {
        let raster = native_raster::Raster::default();
        let painter = Painter::new(
            Fonts::new(data.clone()),
            TextCache::new(raster.clone(), 512, 4)?,
            ImageCache::new(data.clone(), raster.clone(), 12 * 1024 * 1024)?
                .with_auxiliary_roots(None, Some(&save_root))?,
        );
        let audio = Audio::start(data.clone(), move || Ok(Box::new(Sink(seen))))?;
        let services = NativeServices::open(
            native_system::TestSystem::default(),
            NativeMultimedia::new(audio, TestVideo),
        )?;
        Ok(Media::from_native(
            LiveReplay::new(painter, raster),
            services,
        ))
    })
    .unwrap();
    app.preferences.motion = false;
    app.render_at(1000).unwrap();
    app.media.present();
    app.media.check_error().unwrap();
    assert!(app.media.music_path().unwrap().contains("08."));
    std::thread::sleep(std::time::Duration::from_millis(15));
    assert!(
        observe.load(Ordering::SeqCst) > 0,
        "actual BGM08 must produce nonzero PCM"
    );
    assert!(app.media.music_position() > 0.0);
    app.media.audio(2, 0.0);
    assert!(app.media.music_paused());
    app.media.audio_focus(false);
    app.media.audio_focus(true);
    assert!(app.media.music_paused());
    app.media.seek_music(1.0).unwrap();
    app.media.audio(3, 0.0);
    assert!(!app.media.music_paused());
    app.media.music("", 0).unwrap();
    assert!(!app.media.music_active());
    app.start_title_music();
    assert!(app.media.music_path().unwrap().contains("08."));
    app.media.check_error().unwrap();
    println!("ACTUAL APP native BGM08 decoded/mixed, pause/focus preservation, seek, stop/title restart PASS; host fake output, no audible/device claim");
    let saves = app.saves.clone();
    app.shutdown().unwrap();
    drop(app);
    std::fs::remove_dir_all(saves).unwrap();
}

#[test]
#[ignore = "synthetic long MP3 from test-native-audio.sh"]
fn long_mp3_seek_preroll_matches_sequential_decode_not_cold_packet_start() {
    let root = std::env::var_os("BG_NATIVE_AUDIO_FIXTURE")
        .map(std::path::PathBuf::from)
        .unwrap();
    let data = Data::open(&root).unwrap();
    let mut d = Decoder::open(&data, "audio/long.mp3").unwrap();
    for _ in 0..48000 {
        d.next_frame().unwrap().unwrap();
    }
    let expected: Vec<_> = (0..128).map(|_| d.next_frame().unwrap().unwrap()).collect();
    d.seek(1.0).unwrap();
    let mut error = 0.0f32;
    for frame in expected {
        let actual = d.next_frame().unwrap().unwrap();
        for c in 0..2 {
            error = error.max((frame[c] - actual[c]).abs());
        }
    }
    assert!(error < 0.003, "long MP3 seek error={error}");
    println!("LONG MP3 1s seek with bounded pre-roll max delta={error}");
}

#[test]
fn multimedia_public_state_clears_path_duration_position_at_fadeout_request() {
    use blueglass_native::{
        native_audio::{Audio, NativeMultimedia, Output, Video},
        platform::{native::Graphics, runtime::Multimedia},
    };
    struct SilentVideo;
    impl Video for SilentVideo {
        fn check_error(&self) -> Result<(), String> {
            Ok(())
        }
        fn frame(&mut self, _: i32, _: &mut dyn Graphics) -> Result<bool, String> {
            Ok(false)
        }
        fn stop(&mut self) -> Result<(), String> {
            Ok(())
        }
    }
    struct Sink;
    impl Output for Sink {
        fn write(&mut self, _: &[i16]) -> Result<(), String> {
            std::thread::sleep(std::time::Duration::from_millis(1));
            Ok(())
        }
    }
    let (root, data) = fixture();
    let audio = Audio::start(data, || Ok(Box::new(Sink))).unwrap();
    let mut media = NativeMultimedia::new(audio, SilentVideo);
    media.music("audio/08.wav", 0).unwrap();
    media.ambient("audio/08.wav", 0).unwrap();
    media.music("", 1000).unwrap();
    media.ambient("", 1000).unwrap();
    assert!(!media.music_active());
    assert!(!media.ambient_active());
    assert!(media.music_path().is_none());
    assert!(media.music_duration().is_none());
    assert_eq!(media.music_position(), 0.0);
    assert_eq!(media.ambient_position(), 0.0);
    drop(media);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn six_voice_mix_saturates_s16_and_music_sound_volume_are_independent() {
    use blueglass_native::native_audio::{Loop, Mixer};
    let (root, data) = fixture();
    let mut bytes = wave(48000, 1000);
    for chunk in bytes[44..].as_chunks_mut::<2>().0 {
        chunk.copy_from_slice(&23000i16.to_le_bytes());
    }
    std::fs::write(root.join("audio/constant.wav"), bytes).unwrap();
    let mut mixer = Mixer::default();
    for kind in [Loop::Music, Loop::Ambient] {
        mixer
            .play_loop(
                kind,
                "constant".into(),
                Decoder::open(&data, "audio/constant.wav").unwrap(),
                0,
            )
            .unwrap();
    }
    for _ in 0..4 {
        mixer
            .effect(Decoder::open(&data, "audio/constant.wav").unwrap())
            .unwrap();
    }
    let mut pcm = [0i16; 2];
    mixer.render(&mut pcm).unwrap();
    assert_eq!(pcm, [32767; 2]);
    mixer.control(1, 0.0).unwrap();
    mixer.render(&mut pcm).unwrap();
    assert_eq!(pcm, [23000; 2]);
    mixer.control(0, 0.0).unwrap();
    mixer.render(&mut pcm).unwrap();
    assert_eq!(pcm, [0; 2]);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn command_timeout_becomes_sticky_instead_of_allowing_late_silent_state_changes() {
    use blueglass_native::native_audio::{Audio, Output};
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    };
    struct Blocked {
        entered: mpsc::SyncSender<()>,
        release: Arc<AtomicBool>,
        first: bool,
    }
    impl Output for Blocked {
        fn write(&mut self, _: &[i16]) -> Result<(), String> {
            if self.first {
                self.first = false;
                let _ = self.entered.send(());
                while !self.release.load(Ordering::Acquire) {
                    std::thread::sleep(std::time::Duration::from_millis(1));
                }
            }
            Ok(())
        }
    }
    struct Release(Arc<AtomicBool>);
    impl Drop for Release {
        fn drop(&mut self) {
            self.0.store(true, Ordering::Release);
        }
    }
    let (root, data) = fixture();
    let (send, receive) = mpsc::sync_channel(1);
    let flag = Arc::new(AtomicBool::new(false));
    let release = Release(flag.clone());
    let mut audio = Audio::start(data, move || {
        Ok(Box::new(Blocked {
            entered: send,
            release: flag,
            first: true,
        }))
    })
    .unwrap();
    receive.recv().unwrap();
    assert!(audio
        .music("audio/08.wav", 0)
        .unwrap_err()
        .contains("timeout"));
    let sticky = audio.check_error();
    drop(release);
    let _ = audio.stop();
    assert!(
        sticky.is_err(),
        "a timed-out command may not silently execute later as if successful"
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn ambient_seek_restarts_unpaused_while_music_seek_preserves_pause() {
    use blueglass_native::native_audio::{Loop, Mixer};
    let (root, data) = fixture();
    let mut mixer = Mixer::default();
    for kind in [Loop::Music, Loop::Ambient] {
        mixer
            .play_loop(
                kind,
                "08".into(),
                Decoder::open(&data, "audio/08.wav").unwrap(),
                1000,
            )
            .unwrap();
    }
    mixer.pause_ambient(true);
    mixer.control(2, 0.0).unwrap();
    mixer.seek(Loop::Ambient, 0.125).unwrap();
    mixer.seek(Loop::Music, 0.125).unwrap();
    let state = mixer.snapshot();
    assert!(
        !state.ambient.paused,
        "legacy ambient seek halts/replays and clears its manual pause"
    );
    assert!(state.music.paused, "music seek keeps pause");
    let mut pcm = [0i16; 2];
    mixer.render(&mut pcm).unwrap();
    assert!(
        pcm.iter().any(|n| *n != 0),
        "ambient replay cancels pending fade-in"
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn unexpectedly_terminated_output_worker_is_observable_without_another_command() {
    use blueglass_native::native_audio::{Audio, Output};
    struct PanicSink;
    impl Output for PanicSink {
        fn write(&mut self, _: &[i16]) -> Result<(), String> {
            panic!("synthetic output panic")
        }
    }
    let (root, data) = fixture();
    let mut audio = Audio::start(data, || Ok(Box::new(PanicSink))).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(10));
    let error = audio.check_error();
    let _ = audio.stop();
    assert!(
        error.is_err(),
        "a terminated worker cannot leave healthy public state"
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
#[ignore = "read-only player audio manifest; full PCM decode of each prepared asset, no hardware output"]
fn every_prepared_player_audio_decodes_to_eof_and_seeks_with_waveform_parity() {
    let root = std::env::var_os("BG_NATIVE_ASSET_ROOT")
        .map(std::path::PathBuf::from)
        .unwrap();
    let data = Data::open(&root).unwrap();
    let metadata: serde_json::Value =
        serde_json::from_slice(&data.read("audio/.sources.json", 4 * 1024 * 1024).unwrap())
            .unwrap();
    let entries = metadata["entries"].as_object().unwrap();
    let mut checked = 0;
    for name in entries.keys() {
        if std::env::var("BG_NATIVE_AUDIO_CASE").is_ok_and(|only| only != *name) {
            continue;
        }
        let mut d = Decoder::open(&data, &format!("audio/{name}")).unwrap();
        let duration = d.duration().expect("prepared audio duration");
        let target = duration * 0.45;
        let first = (target * d.sample_rate() as f64).round() as u64;
        let mut count = 0;
        let mut reference = Vec::new();
        while let Some(frame) = d.next_frame().unwrap_or_else(|e| panic!("{name}: {e}")) {
            if count >= first && reference.len() < 128 {
                reference.push(frame);
            }
            count += 1;
        }
        assert!(count > 0 && !reference.is_empty(), "{name}");
        d.seek(target).unwrap();
        let mut delta = 0.0f32;
        for expected in reference {
            let actual = d.next_frame().unwrap().unwrap();
            for c in 0..2 {
                delta = delta.max((expected[c] - actual[c]).abs());
            }
        }
        assert!(
            delta < 0.003,
            "{name} middle seek waveform delta={delta} duration={duration} rate={} first={first}",
            d.sample_rate()
        );
        d.seek(0.0).unwrap();
        assert!(d.next_frame().unwrap().is_some());
        checked += 1;
        println!("READONLY PLAYER AUDIO {name} frames={count} duration={duration:.3} middle_seek_delta={delta} PASS");
    }
    assert!(checked > 0);
    println!("READONLY PLAYER AUDIO COMPLETE {checked} assets; no audible output or device proof");
}

#[test]
fn seek_quantizes_half_sample_target_once_without_packet_nanosecond_roundtrip() {
    let (root, data) = fixture();
    std::fs::write(root.join("audio/fractional.wav"), wave(44100, 67810)).unwrap();
    let mut d = Decoder::open(&data, "audio/fractional.wav").unwrap();
    for fraction in [0.15, 0.45, 0.65, 0.85] {
        let target = d.duration().unwrap() * fraction;
        let frame = (target * 44100.0).round() as i64;
        d.seek(target).unwrap();
        let actual = d.next_frame().unwrap().unwrap()[0];
        let expected = ((frame * 97) % 20000 - 10000) as f32 / 32768.0;
        assert!(
            (actual - expected).abs() < 0.0001,
            "fraction={fraction} frame={frame} actual={actual} expected={expected}"
        );
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn recovery_can_construct_multimedia_without_opening_audio_until_first_real_audio_command() {
    use blueglass_native::{
        native_audio::{NativeMultimedia, Video},
        platform::{native::Graphics, runtime::Multimedia},
    };
    use std::{cell::Cell, rc::Rc};
    struct NoFrames;
    impl Video for NoFrames {
        fn check_error(&self) -> Result<(), String> {
            Ok(())
        }
        fn frame(&mut self, _: i32, _: &mut dyn Graphics) -> Result<bool, String> {
            Ok(false)
        }
        fn stop(&mut self) -> Result<(), String> {
            Ok(())
        }
    }
    let calls = Rc::new(Cell::new(0));
    let count = calls.clone();
    let mut media = NativeMultimedia::lazy(
        move || {
            count.set(count.get() + 1);
            Err("no audio port".into())
        },
        NoFrames,
    );
    media.check_error().unwrap();
    assert!(!media.music_active());
    assert!(!media.ambient_active());
    media.stop_title_movie().unwrap();
    assert_eq!(calls.get(), 0);
    assert!(media.audio(0, 1.0).is_err());
    assert!(media.check_error().unwrap_err().contains("no audio port"));
    assert!(media.music("audio/08.ogg", 0).is_err());
    assert_eq!(
        calls.get(),
        1,
        "failed port may not reopen on every command"
    );
}
