#![cfg(feature = "native-audio")]
// Exercise the actual VitaOutput Rust driver with a deferred-consumption ABI.
// No hardware output: a successful write accepts rather than consumes the PCM.
pub use blueglass_native::diagnostic_log;
use blueglass_native::native_audio::{Output, FRAMES};
#[path = "../src/native_audio/output.rs"]
mod production_output;
use std::sync::Mutex;
#[derive(Default)]
struct Hardware {
    pending: Option<(usize, Vec<i16>)>,
    pointers: Vec<usize>,
    corrupted: bool,
    closes: usize,
}
static HARDWARE: Mutex<Hardware> = Mutex::new(Hardware {
    pending: None,
    pointers: Vec::new(),
    corrupted: false,
    closes: 0,
});
fn retained_pcm_unchanged(hw: &mut Hardware) -> bool {
    let unchanged = hw.pending.as_ref().is_none_or(|(address, expected)| {
        // Production output must keep accepted memory alive until next call or drain.
        let actual = unsafe { std::slice::from_raw_parts(*address as *const i16, expected.len()) };
        actual == expected
    });
    hw.corrupted |= !unchanged;
    unchanged
}
#[no_mangle]
extern "C" fn ngaudio_open() -> i32 {
    21
}
#[no_mangle]
extern "C" fn ngaudio_write(port: i32, pcm: *const i16, samples: usize) -> i32 {
    let mut hw = HARDWARE.lock().unwrap();
    if port != 21 || pcm.is_null() || samples != 1024 || !(pcm as usize).is_multiple_of(64) {
        return -70;
    }
    if !retained_pcm_unchanged(&mut hw) {
        return -71;
    }
    let samples = unsafe { std::slice::from_raw_parts(pcm, samples) };
    hw.pending = Some((pcm as usize, samples.to_vec()));
    hw.pointers.push(pcm as usize);
    0
}
#[no_mangle]
extern "C" fn ngaudio_close(port: i32) -> i32 {
    let mut hw = HARDWARE.lock().unwrap();
    if port != 21 || !retained_pcm_unchanged(&mut hw) {
        return -72;
    }
    hw.pending = None;
    hw.closes += 1;
    0
}
#[repr(align(64))]
struct Mix([i16; 1024]);
#[test]
fn real_vita_output_owns_alternating_pcm_until_next_accept_and_final_drain() {
    *HARDWARE.lock().unwrap() = Hardware::default();
    let mut output = production_output::VitaOutput::open().unwrap();
    let mut mix = Mix([0; 1024]);
    for block in 0..32i16 {
        mix.0.fill(block * 37);
        output
            .write(&mix.0)
            .expect("accepted hardware PCM overwritten before playback");
        // A caller is entitled to reuse its mixing scratch after write returns.
        mix.0.fill(-1234);
    }
    assert!(output.write(&[0; 8]).is_err());
    // Drain happens while driver-owned PCM still exists, not after worker scratch dies.
    drop(output);
    let hw = HARDWARE.lock().unwrap();
    assert!(!hw.corrupted);
    assert_eq!(hw.closes, 1);
    assert!(hw.pending.is_none());
    assert_eq!(hw.pointers.len(), 32);
    assert_ne!(hw.pointers[0], hw.pointers[1]);
    for n in 2..hw.pointers.len() {
        assert_eq!(hw.pointers[n], hw.pointers[n % 2]);
    }
}
