//! Complete audio half wired to the existing native platform contract. A real
//! Video implementation remains mandatory: no production silent/black stub.
use super::Audio;
#[cfg(target_os = "vita")]
use crate::pak::Data;
use crate::platform::{native::Graphics, runtime::Multimedia};
pub trait Video {
    fn check_error(&self) -> Result<(), String>;
    fn frame(&mut self, kind: i32, graphics: &mut dyn Graphics) -> Result<bool, String>;
    fn stop(&mut self) -> Result<(), String>;
}
pub struct NativeMultimedia<V: Video> {
    audio: Option<Audio>,
    open_audio: Option<Box<dyn FnOnce() -> Result<Audio, String>>>,
    audio_error: Option<String>,
    video: V,
}
impl<V: Video> NativeMultimedia<V> {
    pub fn new(audio: Audio, video: V) -> Self {
        Self {
            audio: Some(audio),
            open_audio: None,
            audio_error: None,
            video,
        }
    }
    /// Recovery screens draw without requiring an audio port. The first actual
    /// audio command opens the REAL worker; failures latch, never report success.
    pub fn lazy(open: impl FnOnce() -> Result<Audio, String> + 'static, video: V) -> Self {
        Self {
            audio: None,
            open_audio: Some(Box::new(open)),
            audio_error: None,
            video,
        }
    }
    fn audio_driver(&mut self) -> Result<&mut Audio, String> {
        if let Some(error) = &self.audio_error {
            return Err(error.clone());
        }
        if self.audio.is_none() {
            let open = self
                .open_audio
                .take()
                .ok_or("Native audio factory already consumed")?;
            match open() {
                Ok(audio) => self.audio = Some(audio),
                Err(error) => {
                    self.audio_error = Some(error.clone());
                    return Err(error);
                }
            }
        }
        Ok(self.audio.as_mut().unwrap())
    }
    fn snapshot(&self) -> Result<super::Snapshot, String> {
        if let Some(error) = &self.audio_error {
            return Err(error.clone());
        }
        self.audio
            .as_ref()
            .map_or_else(|| Ok(super::Snapshot::default()), Audio::snapshot)
    }
    #[cfg(target_os = "vita")]
    pub fn open_vita(data: Data, video: V) -> Result<Self, String> {
        Ok(Self::lazy(
            move || Audio::start(data, super::VitaOutput::open),
            video,
        ))
    }
}
impl<V: Video> Multimedia for NativeMultimedia<V> {
    fn check_error(&self) -> Result<(), String> {
        if let Some(error) = &self.audio_error {
            return Err(error.clone());
        }
        if let Some(audio) = &self.audio {
            audio.check_error()?;
        }
        self.video.check_error()
    }
    fn music(&mut self, path: &str, fade_ms: i32) -> Result<(), String> {
        self.audio_driver()?.music(path, fade_ms)
    }
    fn ambient(&mut self, path: &str, fade_ms: u32) -> Result<(), String> {
        self.audio_driver()?.ambient(path, fade_ms)
    }
    fn effect(&mut self, path: &str) -> Result<(), String> {
        self.audio_driver()?.effect(path)
    }
    fn audio(&mut self, code: i32, value: f64) -> Result<(), String> {
        self.audio_driver()?.control(code, value)
    }
    fn title_movie(&mut self, kind: i32, graphics: &mut dyn Graphics) -> Result<bool, String> {
        self.video.frame(kind, graphics)
    }
    fn stop_title_movie(&mut self) -> Result<(), String> {
        self.video.stop()
    }
    fn audio_focus(&mut self, resume: bool) -> Result<(), String> {
        self.audio_driver()?.focus(resume)
    }
    fn music_path(&self) -> Option<String> {
        self.snapshot().ok().and_then(|s| s.music.path)
    }
    fn music_paused(&self) -> bool {
        self.snapshot().is_ok_and(|s| s.music.paused)
    }
    fn ambient_paused(&self) -> bool {
        self.snapshot().is_ok_and(|s| s.ambient.paused)
    }
    fn pause_ambient(&mut self, pause: bool) -> Result<(), String> {
        self.audio_driver()?.pause_ambient(pause)
    }
    fn music_active(&self) -> bool {
        self.snapshot()
            .is_ok_and(|s| s.music.active && s.music.path.is_some())
    }
    fn ambient_active(&self) -> bool {
        self.snapshot()
            .is_ok_and(|s| s.ambient.active && s.ambient.path.is_some())
    }
    fn music_duration(&self) -> Option<f64> {
        self.snapshot()
            .ok()
            .and_then(|s| s.music.path.and(s.music.duration))
    }
    fn music_position(&self) -> f64 {
        self.snapshot().map_or(0.0, |s| {
            if s.music.path.is_some() {
                s.music.position
            } else {
                0.0
            }
        })
    }
    fn ambient_position(&self) -> f64 {
        self.snapshot().map_or(0.0, |s| {
            if s.ambient.path.is_some() {
                s.ambient.position
            } else {
                0.0
            }
        })
    }
    fn seek_music(&mut self, pos: f64) -> Result<(), String> {
        self.audio_driver()?.seek_music(pos)
    }
    fn seek_ambient(&mut self, pos: f64) -> Result<(), String> {
        self.audio_driver()?.seek_ambient(pos)
    }
    fn restore_loops(
        &mut self,
        music: &str,
        ambient: &str,
        mp: Option<f64>,
        ap: Option<f64>,
    ) -> Result<(), String> {
        self.audio_driver()?.restore(music, ambient, mp, ap)
    }
}
