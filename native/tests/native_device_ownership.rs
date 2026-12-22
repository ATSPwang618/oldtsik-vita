#![cfg(feature = "native-gxm")]
pub use blueglass_native::{diagnostic_log, render2d};
#[path = "../src/native_gxm.rs"]
mod binding;
use std::{
    ffi::{c_char, c_void},
    sync::atomic::{AtomicUsize, Ordering},
};
static CLOSES: AtomicUsize = AtomicUsize::new(0);
static DESTROYS: AtomicUsize = AtomicUsize::new(0);
#[no_mangle]
extern "C" fn ngxm_open(_: *mut c_char, _: usize) -> *mut c_void {
    Box::into_raw(Box::new(7u8)).cast()
}
#[no_mangle]
unsafe extern "C" fn ngxm_close(raw: *mut c_void) {
    drop(Box::from_raw(raw.cast::<u8>()));
    CLOSES.fetch_add(1, Ordering::SeqCst);
}
#[no_mangle]
extern "C" fn ngxm_error(_: *mut c_void) -> *const c_char {
    c"mock binding error".as_ptr()
}
#[no_mangle]
unsafe extern "C" fn ngxm_texture_create(
    _: *mut c_void,
    _: u32,
    _: u32,
    _: i32,
    _: *const u8,
    _: usize,
    id: *mut u32,
) -> i32 {
    *id = 1;
    0
}
#[no_mangle]
extern "C" fn ngxm_texture_update(
    _: *mut c_void,
    _: u32,
    _: u32,
    _: u32,
    _: u32,
    _: u32,
    _: *const u8,
    _: usize,
) -> i32 {
    0
}
#[no_mangle]
extern "C" fn ngxm_texture_destroy(_: *mut c_void, _: u32) -> i32 {
    assert_eq!(CLOSES.load(Ordering::SeqCst), 0);
    DESTROYS.fetch_add(1, Ordering::SeqCst);
    0
}
#[no_mangle]
extern "C" fn ngxm_draw(
    _: *mut c_void,
    _: u32,
    _: u32,
    _: u32,
    _: *const render2d::Vertex,
    _: usize,
    _: *const render2d::Batch,
    _: usize,
    _: *const u8,
) -> i32 {
    0
}
#[no_mangle]
unsafe extern "C" fn ngxm_read_rgba(
    _: *mut c_void,
    _: u32,
    _: u32,
    _: u32,
    rgba: *mut u8,
    bytes: usize,
) -> i32 {
    std::slice::from_raw_parts_mut(rgba, bytes).fill(74);
    0
}
#[no_mangle]
extern "C" fn ngxm_video_capture(
    _: *mut c_void,
    id: u32,
    data: *const u8,
    width: u32,
    height: u32,
    bytes: usize,
) -> i32 {
    assert_eq!(id, 1);
    assert!(!data.is_null());
    assert_eq!((width, height, bytes), (960, 544, 960 * 544 * 3 / 2));
    0
}
#[no_mangle]
extern "C" fn ngxm_present(_: *mut c_void) -> i32 {
    0
}
#[no_mangle]
extern "C" fn ngxm_buttons() -> u32 {
    0
}
#[test]
fn texture_owns_shared_context_and_device_clones_share_target_identity() {
    let device = binding::Device::open().unwrap();
    let clone = device.clone();
    let mut texture = device.upload_rgba(2, 2, &[255; 16]).unwrap();
    let target: binding::Texture = device.target(960, 544).unwrap();
    assert_eq!(texture.id().0, 1);
    assert_eq!(texture.dimensions(), (2, 2));
    texture.update_rgba(0, 0, 2, 2, &[128; 16]).unwrap();
    assert_eq!(clone.buttons(), 0);
    clone.present().unwrap();
    clone
        .draw(
            &render2d::Encoder::new(960, 544).unwrap(),
            Some(&target),
            render2d::Color::WHITE,
        )
        .unwrap();
    let (size, rgba) = clone.read_rgba(Some(&target)).unwrap();
    assert_eq!(size, (960, 544));
    assert_eq!(rgba[0], 74);
    #[repr(align(64))]
    #[derive(Clone)]
    struct Block([u8; 64]);
    let bytes = vec![Block([0; 64]); 960 * 544 * 3 / 2 / 64];
    unsafe { clone.capture_video(bytes[0].0.as_ptr(), 960, 544, 960 * 544 * 3 / 2, &target) }
        .unwrap();
    assert!(unsafe {
        clone.capture_video(bytes[0].0.as_ptr(), 960, 544, 960 * 544 * 3 / 2, &texture)
    }
    .is_err());
    drop(device);
    assert_eq!(CLOSES.load(Ordering::SeqCst), 0);
    drop(clone);
    assert_eq!(CLOSES.load(Ordering::SeqCst), 0);
    drop(target);
    assert_eq!(CLOSES.load(Ordering::SeqCst), 0);
    drop(texture);
    assert_eq!(DESTROYS.load(Ordering::SeqCst), 2);
    assert_eq!(CLOSES.load(Ordering::SeqCst), 1);
}
