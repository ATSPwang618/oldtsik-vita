//! Deterministic host TEST services. No audio/video device or Vita APIs are
//! exercised; this explicit fixture exists only to verify actual native App paint.
use blueglass_native::platform::native::{Graphics, Services};
#[derive(Default)]
pub struct TestServices;
impl Services for TestServices {
    fn check_error(&self) -> Result<(), String> {
        Ok(())
    }
    fn pace_frame(&mut self) -> Result<(), String> {
        Ok(())
    }
    fn delay(&mut self, _: i32) {}
    fn ticks(&mut self) -> u32 {
        1000
    }
    fn poll(&mut self, _: bool) -> (i32, i32, i32) {
        (0, 0, 0)
    }
    fn music(&mut self, _: &str, _: i32) -> Result<(), String> {
        Ok(())
    }
    fn ambient(&mut self, _: &str, _: u32) -> Result<(), String> {
        Ok(())
    }
    fn effect(&mut self, _: &str) -> Result<(), String> {
        Ok(())
    }
    fn audio(&mut self, _: i32, _: f64) -> Result<(), String> {
        Ok(())
    }
    fn title_movie(&mut self, _: i32, _: &mut dyn Graphics) -> Result<bool, String> {
        Ok(false)
    }
    fn stop_title_movie(&mut self) -> Result<(), String> {
        Ok(())
    }
    fn audio_focus(&mut self, _: bool) -> Result<(), String> {
        Ok(())
    }
    fn music_path(&self) -> Option<String> {
        None
    }
    fn music_paused(&self) -> bool {
        false
    }
    fn ambient_paused(&self) -> bool {
        false
    }
    fn pause_ambient(&mut self, _: bool) -> Result<(), String> {
        Ok(())
    }
    fn music_active(&self) -> bool {
        false
    }
    fn ambient_active(&self) -> bool {
        false
    }
    fn music_duration(&self) -> Option<f64> {
        None
    }
    fn music_position(&self) -> f64 {
        0.0
    }
    fn ambient_position(&self) -> f64 {
        0.0
    }
    fn seek_music(&mut self, _: f64) -> Result<(), String> {
        Err("No test music loaded".into())
    }
    fn seek_ambient(&mut self, _: f64) -> Result<(), String> {
        Err("No test ambient loaded".into())
    }
    fn restore_loops(
        &mut self,
        _: &str,
        _: &str,
        _: Option<f64>,
        _: Option<f64>,
    ) -> Result<(), String> {
        Ok(())
    }
}

impl blueglass_native::platform::runtime::Multimedia for TestServices {
    fn check_error(&self) -> Result<(), String> {
        blueglass_native::platform::native::Services::check_error(self)
    }
    fn music(&mut self, path: &str, fade_ms: i32) -> Result<(), String> {
        blueglass_native::platform::native::Services::music(self, path, fade_ms)
    }
    fn ambient(&mut self, path: &str, fade_ms: u32) -> Result<(), String> {
        blueglass_native::platform::native::Services::ambient(self, path, fade_ms)
    }
    fn effect(&mut self, path: &str) -> Result<(), String> {
        blueglass_native::platform::native::Services::effect(self, path)
    }
    fn audio(&mut self, code: i32, value: f64) -> Result<(), String> {
        blueglass_native::platform::native::Services::audio(self, code, value)
    }
    fn title_movie(&mut self, kind: i32, graphics: &mut dyn Graphics) -> Result<bool, String> {
        blueglass_native::platform::native::Services::title_movie(self, kind, graphics)
    }
    fn stop_title_movie(&mut self) -> Result<(), String> {
        blueglass_native::platform::native::Services::stop_title_movie(self)
    }
    fn audio_focus(&mut self, resume: bool) -> Result<(), String> {
        blueglass_native::platform::native::Services::audio_focus(self, resume)
    }
    fn music_path(&self) -> Option<String> {
        blueglass_native::platform::native::Services::music_path(self)
    }
    fn music_paused(&self) -> bool {
        blueglass_native::platform::native::Services::music_paused(self)
    }
    fn ambient_paused(&self) -> bool {
        blueglass_native::platform::native::Services::ambient_paused(self)
    }
    fn pause_ambient(&mut self, pause: bool) -> Result<(), String> {
        blueglass_native::platform::native::Services::pause_ambient(self, pause)
    }
    fn music_active(&self) -> bool {
        blueglass_native::platform::native::Services::music_active(self)
    }
    fn ambient_active(&self) -> bool {
        blueglass_native::platform::native::Services::ambient_active(self)
    }
    fn music_duration(&self) -> Option<f64> {
        blueglass_native::platform::native::Services::music_duration(self)
    }
    fn music_position(&self) -> f64 {
        blueglass_native::platform::native::Services::music_position(self)
    }
    fn ambient_position(&self) -> f64 {
        blueglass_native::platform::native::Services::ambient_position(self)
    }
    fn seek_music(&mut self, position: f64) -> Result<(), String> {
        blueglass_native::platform::native::Services::seek_music(self, position)
    }
    fn seek_ambient(&mut self, position: f64) -> Result<(), String> {
        blueglass_native::platform::native::Services::seek_ambient(self, position)
    }
    fn restore_loops(
        &mut self,
        music: &str,
        ambient: &str,
        music_pos: Option<f64>,
        ambient_pos: Option<f64>,
    ) -> Result<(), String> {
        blueglass_native::platform::native::Services::restore_loops(
            self,
            music,
            ambient,
            music_pos,
            ambient_pos,
        )
    }
}
