//! Borrowed decoder frame must be copied by GXM before the next player poll.
use super::SceneDevice;
use std::marker::PhantomData;
pub struct MappedFrame<'player> {
    data: *const u8,
    width: u32,
    height: u32,
    bytes: usize,
    timestamp: u64,
    _owner: PhantomData<&'player mut ()>,
    release: Option<(
        *mut std::ffi::c_void,
        unsafe extern "C" fn(*mut std::ffi::c_void),
    )>,
}
impl<'player> MappedFrame<'player> {
    /// # Safety
    /// The complete span must be valid for this borrow. For GXM use it must also
    /// be GPU mapped and must not be recycled/written until capture returns.
    pub unsafe fn from_raw(
        data: *const u8,
        width: u32,
        height: u32,
        bytes: usize,
        timestamp: u64,
    ) -> Result<Self, String> {
        if data.is_null()
            || (data as usize) & 63 != 0
            || width != 960
            || !matches!(height, 540 | 544)
            || bytes != width as usize * height as usize * 3 / 2
        {
            return Err("Invalid mapped decoder frame".into());
        }
        Ok(Self {
            data,
            width,
            height,
            bytes,
            timestamp,
            _owner: PhantomData,
            release: None,
        })
    }
    /// # Safety
    /// Context/callback must remain live for the player borrow and release only
    /// the matching pinned frame. Called once after the final GPU consumer.
    #[cfg(any(target_os = "vita", test))]
    pub(crate) unsafe fn with_release(
        mut self,
        context: *mut std::ffi::c_void,
        callback: unsafe extern "C" fn(*mut std::ffi::c_void),
    ) -> Self {
        self.release = Some((context, callback));
        self
    }
    pub fn data(&self) -> *const u8 {
        self.data
    }
    pub fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }
    pub fn bytes(&self) -> usize {
        self.bytes
    }
    pub fn timestamp(&self) -> u64 {
        self.timestamp
    }
}
pub trait VideoDevice: SceneDevice {
    /// Must finish reads of the borrowed decoder allocation before returning. The
    /// retained target contains owned RGBA pixels, not a borrowed decoder pointer.
    fn capture_video(&self, frame: &MappedFrame<'_>, target: &Self::Target) -> Result<(), String>;
}
#[cfg(all(target_os = "vita", feature = "native-gxm"))]
impl VideoDevice for super::GxmUpload {
    fn capture_video(&self, frame: &MappedFrame<'_>, target: &Self::Target) -> Result<(), String> {
        let (w, h) = frame.dimensions();
        unsafe {
            self.0
                .capture_video(frame.data(), w, h, frame.bytes(), target)
        }
    }
}

impl Drop for MappedFrame<'_> {
    fn drop(&mut self) {
        if let Some((context, release)) = self.release.take() {
            unsafe { release(context) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    #[repr(align(64))]
    #[derive(Clone)]
    struct Block([u8; 64]);
    unsafe extern "C" fn release(context: *mut std::ffi::c_void) {
        unsafe { &*context.cast::<AtomicUsize>() }.fetch_add(1, Ordering::SeqCst);
    }
    #[test]
    fn borrowed_decoder_frame_releases_pin_once_on_drop() {
        let bytes = vec![Block([0; 64]); 960 * 544 * 3 / 2 / 64];
        let calls = AtomicUsize::new(0);
        let frame =
            unsafe { MappedFrame::from_raw(bytes[0].0.as_ptr(), 960, 544, 960 * 544 * 3 / 2, 0) }
                .unwrap();
        let frame = unsafe {
            frame.with_release((&calls as *const AtomicUsize).cast_mut().cast(), release)
        };
        assert_eq!(calls.load(Ordering::SeqCst), 0);
        drop(frame);
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }
}
