//! Real Vita output. Acceptance is not playback completion: keep two owned PCM
//! slots alive through the next accepted write and the final drain, like the
//! SDK output queue contract requires. The caller may immediately reuse scratch.
use super::{Output, FRAMES};
extern "C" {
    fn ngaudio_open() -> i32;
    fn ngaudio_write(port: i32, pcm: *const i16, samples: usize) -> i32;
    fn ngaudio_close(port: i32) -> i32;
}
#[repr(C, align(64))]
struct Pcm([i16; FRAMES * 2]);
pub struct VitaOutput {
    port: i32,
    buffers: [Pcm; 2],
    next: usize,
    logged_signal: bool,
}
impl VitaOutput {
    pub fn open() -> Result<Box<dyn Output>, String> {
        let port = unsafe { ngaudio_open() };
        if port < 0 {
            Err(format!("Native audio port open: {port:#x}"))
        } else {
            crate::diagnostic_log::write(
                crate::diagnostic_log::Level::Info,
                format_args!("AUDIO native output port={port} rate=48000 frames={FRAMES} stereo_s16 owned_buffers=2"),
            );
            Ok(Box::new(Self {
                port,
                buffers: [Pcm([0; FRAMES * 2]), Pcm([0; FRAMES * 2])],
                next: 0,
                logged_signal: false,
            }))
        }
    }
}
impl Output for VitaOutput {
    fn write(&mut self, pcm: &[i16]) -> Result<(), String> {
        if pcm.len() != FRAMES * 2 {
            return Err("Invalid native PCM output block length".into());
        }
        let buffer = &mut self.buffers[self.next].0;
        buffer.copy_from_slice(pcm);
        let rc = unsafe { ngaudio_write(self.port, buffer.as_ptr(), buffer.len()) };
        if rc < 0 {
            Err(format!("Native audio output: {rc:#x}"))
        } else {
            // The previous slot has finished when this acceptance returns; the
            // just-submitted slot must remain immutable until the next call.
            self.next ^= 1;
            if !self.logged_signal {
                let peak = pcm
                    .iter()
                    .map(|sample| i32::from(*sample).abs())
                    .max()
                    .unwrap_or(0);
                if peak != 0 {
                    self.logged_signal = true;
                    crate::diagnostic_log::write(
                        crate::diagnostic_log::Level::Info,
                        format_args!("AUDIO first PCM accepted peak_s16={peak} owned_buffers=2 (not audible verification)"),
                    );
                }
            }
            Ok(())
        }
    }
}
impl Drop for VitaOutput {
    fn drop(&mut self) {
        // Rust drops fields only AFTER this method, so both hardware-readable
        // buffers remain allocated while ngaudio_close drains the port.
        let rc = unsafe { ngaudio_close(self.port) };
        if rc < 0 {
            crate::diagnostic_log::write(
                crate::diagnostic_log::Level::Error,
                format_args!("AUDIO drain/release failed {rc:#x}"),
            );
        }
    }
}
