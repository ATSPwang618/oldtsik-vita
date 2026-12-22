#[cfg(all(feature = "media", feature = "native-frontend"))]
compile_error!("SDL media and native-frontend are different backends");
#[cfg(all(
    feature = "frontend",
    not(any(feature = "media", feature = "native-frontend"))
))]
compile_error!("frontend requires media or native-frontend");
#[cfg(feature = "frontend")]
pub mod app;
#[cfg(feature = "frontend")]
pub mod intro;
pub mod ir;
pub mod pak;
#[cfg(feature = "frontend")]
pub mod platform;
pub mod save;
pub mod text;
pub mod ui;
pub mod vm;

pub mod assets;
#[cfg(feature = "frontend")]
mod render;
#[cfg(feature = "frontend")]
mod settings;

#[cfg(feature = "frontend")]
mod menu;

pub mod transition;

pub mod gallery;

pub mod chart;

#[cfg(feature = "frontend")]
mod chart_app;

#[cfg(feature = "frontend")]
mod chart_render;

pub mod affection;
#[cfg(feature = "frontend")]
mod affection_ui;

pub mod audio;

#[cfg(feature = "frontend")]
mod title;

pub mod localized_story;
pub mod localized_ui;
pub mod story_overlay;

#[cfg(feature = "frontend")]
pub mod startup;

#[cfg(feature = "frontend")]
mod chart_canvas;
#[cfg(feature = "frontend")]
mod chart_reference;
#[cfg(feature = "frontend")]
mod music_ui;

#[cfg(feature = "frontend")]
mod data_ui;

#[cfg(any(feature = "native-assets", feature = "media"))]
mod sky;

pub mod ui_motion;

pub mod reading_motion;

#[cfg(feature = "frontend")]
mod fusion_style;

pub mod diagnostic_log;

pub mod frame_profile;

pub mod render2d;

#[cfg(feature = "native-gxm")]
pub mod native_gxm;

#[cfg(feature = "native-assets")]
pub mod native_assets;

#[cfg(feature = "native-audio")]
pub mod native_audio;

#[cfg(feature = "native-video")]
pub mod native_video;
