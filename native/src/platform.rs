//! Platform selection: shared App code must not depend on SDL FFI.
#[cfg(feature = "media")]
mod sdl;
#[cfg(feature = "media")]
pub use sdl::*;
#[cfg(feature = "native-frontend")]
pub mod native;
#[cfg(feature = "native-frontend")]
pub use native::{FontInfo, Media};

#[cfg(feature = "native-frontend")]
pub mod runtime;
