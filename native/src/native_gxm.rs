//! Native Vita GXM device binding; host builds only exercise render2d contracts.
//! Device clones and textures share one UI-thread-bound context lease. The last
//! owner closes GXM only after every texture has been destroyed.
#[cfg(any(target_os = "vita", test))]
mod vita {
    use crate::render2d::{Batch, Color, Encoder, TextureId, Vertex};
    use std::{
        ffi::{c_char, c_void, CStr},
        ptr::NonNull,
        rc::Rc,
    };
    // C emits only three fixed-size observations. Format/queue here instead of
    // calling the console sink from GXM, so transport stalls stay off the UI thread.
    #[no_mangle]
    extern "C" fn bg_native_gxm_log(line: *const c_char) {
        if !line.is_null() {
            let text = unsafe { CStr::from_ptr(line) }.to_string_lossy();
            crate::diagnostic_log::write(
                crate::diagnostic_log::Level::Info,
                format_args!("{}", text.trim_end()),
            );
        }
    }
    extern "C" {
        fn ngxm_open(error: *mut c_char, capacity: usize) -> *mut c_void;
        fn ngxm_close(device: *mut c_void);
        fn ngxm_error(device: *mut c_void) -> *const c_char;
        fn ngxm_texture_create(
            device: *mut c_void,
            width: u32,
            height: u32,
            target: i32,
            rgba: *const u8,
            bytes: usize,
            id: *mut u32,
        ) -> i32;
        fn ngxm_texture_update(
            device: *mut c_void,
            id: u32,
            x: u32,
            y: u32,
            width: u32,
            height: u32,
            rgba: *const u8,
            bytes: usize,
        ) -> i32;
        fn ngxm_texture_destroy(device: *mut c_void, id: u32) -> i32;
        fn ngxm_draw(
            device: *mut c_void,
            target: u32,
            width: u32,
            height: u32,
            vertices: *const Vertex,
            nv: usize,
            batches: *const Batch,
            nb: usize,
            clear: *const u8,
        ) -> i32;
        fn ngxm_read_rgba(
            device: *mut c_void,
            target: u32,
            width: u32,
            height: u32,
            rgba: *mut u8,
            bytes: usize,
        ) -> i32;
        fn ngxm_video_capture(
            g: *mut c_void,
            target: u32,
            data: *const u8,
            width: u32,
            height: u32,
            bytes: usize,
        ) -> i32;
        fn ngxm_present(device: *mut c_void) -> i32;
        fn ngxm_buttons() -> u32;
    }
    struct Context {
        raw: NonNull<c_void>,
    }
    #[derive(Clone)]
    pub struct Device {
        context: Rc<Context>,
    }
    pub struct Texture {
        owner: Device,
        id: TextureId,
        size: (u32, u32),
        target: bool,
    }
    impl Device {
        pub fn open() -> Result<Self, String> {
            let mut message = [0i8; 192];
            let raw = unsafe { ngxm_open(message.as_mut_ptr(), message.len()) };
            NonNull::new(raw)
                .map(|raw| Self {
                    context: Rc::new(Context { raw }),
                })
                .ok_or_else(|| {
                    unsafe { CStr::from_ptr(message.as_ptr()) }
                        .to_string_lossy()
                        .into_owned()
                })
        }
        fn check(&self, code: i32) -> Result<(), String> {
            if code < 0 {
                Err(
                    unsafe { CStr::from_ptr(ngxm_error(self.context.raw.as_ptr())) }
                        .to_string_lossy()
                        .into_owned(),
                )
            } else {
                Ok(())
            }
        }
        pub fn upload_rgba(&self, width: u32, height: u32, rgba: &[u8]) -> Result<Texture, String> {
            if width == 0
                || height == 0
                || width > 4096
                || height > 4096
                || rgba.len() != (width as usize) * (height as usize) * 4
            {
                return Err("Invalid RGBA texture bytes/dimensions".into());
            }
            self.create(width, height, false, Some(rgba))
        }
        /// # Safety
        /// Decoder span must be valid and GPU mapped until this call returns.
        pub unsafe fn capture_video(
            &self,
            data: *const u8,
            width: u32,
            height: u32,
            bytes: usize,
            target: &Texture,
        ) -> Result<(), String> {
            if !Rc::ptr_eq(&self.context, &target.owner.context)
                || target.dimensions() != (960, 544)
            {
                return Err("Video target belongs to another device or size".into());
            }
            self.check(unsafe {
                ngxm_video_capture(
                    self.context.raw.as_ptr(),
                    target.id.0,
                    data,
                    width,
                    height,
                    bytes,
                )
            })
        }
        pub fn target(&self, width: u32, height: u32) -> Result<Texture, String> {
            self.create(width, height, true, None)
        }
        fn create(
            &self,
            width: u32,
            height: u32,
            target: bool,
            pixels: Option<&[u8]>,
        ) -> Result<Texture, String> {
            let mut id = 0;
            let (ptr, bytes) = pixels.map_or((std::ptr::null(), 0), |p| (p.as_ptr(), p.len()));
            self.check(unsafe {
                ngxm_texture_create(
                    self.context.raw.as_ptr(),
                    width,
                    height,
                    target.into(),
                    ptr,
                    bytes,
                    &mut id,
                )
            })?;
            Ok(Texture {
                owner: self.clone(),
                id: TextureId(id),
                size: (width, height),
                target,
            })
        }
        pub fn draw(
            &self,
            commands: &Encoder,
            target: Option<&Texture>,
            clear: Color,
        ) -> Result<(), String> {
            let (width, height) = commands.dimensions();
            if let Some(t) = target {
                if !Rc::ptr_eq(&self.context, &t.owner.context)
                    || !t.target
                    || t.size != (width, height)
                {
                    return Err(
                        "Output target belongs to another device or has wrong size/type".into(),
                    );
                }
            } else if (width, height) != (960, 544) {
                return Err("Screen encoder must be 960x544".into());
            }
            self.check(unsafe {
                ngxm_draw(
                    self.context.raw.as_ptr(),
                    target.map_or(0, |t| t.id.0),
                    width,
                    height,
                    commands.vertices().as_ptr(),
                    commands.vertices().len(),
                    commands.batches().as_ptr(),
                    commands.batches().len(),
                    clear.0.as_ptr(),
                )
            })
        }
        pub fn read_rgba(&self, target: Option<&Texture>) -> Result<((u32, u32), Vec<u8>), String> {
            let size = if let Some(t) = target {
                if !Rc::ptr_eq(&self.context, &t.owner.context) || !t.target {
                    return Err("Screenshot target context/type mismatch".into());
                }
                t.size
            } else {
                (960, 544)
            };
            let mut rgba = vec![0u8; size.0 as usize * size.1 as usize * 4];
            self.check(unsafe {
                ngxm_read_rgba(
                    self.context.raw.as_ptr(),
                    target.map_or(0, |t| t.id.0),
                    size.0,
                    size.1,
                    rgba.as_mut_ptr(),
                    rgba.len(),
                )
            })?;
            Ok((size, rgba))
        }
        pub fn present(&self) -> Result<(), String> {
            self.check(unsafe { ngxm_present(self.context.raw.as_ptr()) })
        }
        pub fn buttons(&self) -> u32 {
            unsafe { ngxm_buttons() }
        }
    }
    impl Texture {
        /// A UI-thread-only atlas patch. Finishes prior GPU use before writing.
        pub fn update_rgba(
            &mut self,
            x: u32,
            y: u32,
            width: u32,
            height: u32,
            rgba: &[u8],
        ) -> Result<(), String> {
            self.owner.check(unsafe {
                ngxm_texture_update(
                    self.owner.context.raw.as_ptr(),
                    self.id.0,
                    x,
                    y,
                    width,
                    height,
                    rgba.as_ptr(),
                    rgba.len(),
                )
            })
        }
        pub fn id(&self) -> TextureId {
            self.id
        }
        pub fn dimensions(&self) -> (u32, u32) {
            self.size
        }
    }
    impl Drop for Texture {
        fn drop(&mut self) {
            let _ = unsafe { ngxm_texture_destroy(self.owner.context.raw.as_ptr(), self.id.0) };
        }
    }
    impl Drop for Context {
        fn drop(&mut self) {
            unsafe {
                ngxm_close(self.raw.as_ptr());
            }
        }
    }
}
#[cfg(any(target_os = "vita", test))]
pub use vita::{Device, Texture};
