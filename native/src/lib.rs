#[cfg(feature = "media")]
pub mod app;
#[cfg(feature = "media")]
pub mod intro;
pub mod ir;
pub mod pak;
#[cfg(feature = "media")]
pub mod platform;
pub mod save;
pub mod text;
pub mod ui;
pub mod vm;

pub mod assets;
#[cfg(feature = "media")]
mod render;
#[cfg(feature = "media")]
mod settings;

#[cfg(feature = "media")]
mod menu;

pub mod transition;

pub mod gallery;

pub mod chart;

#[cfg(feature = "media")]
mod chart_app;

#[cfg(feature = "media")]
mod chart_render;

pub mod affection;
#[cfg(feature = "media")]
mod affection_ui;

pub mod audio;

#[cfg(feature = "media")]
mod title;

pub mod story_overlay;

#[cfg(feature = "media")]
pub mod startup;

#[cfg(feature = "media")]
mod chart_canvas;
#[cfg(feature = "media")]
mod chart_reference;
#[cfg(feature = "media")]
mod music_ui;

#[cfg(feature = "media")]
mod data_ui;

pub mod ui_motion;

pub mod reading_motion;

#[cfg(feature = "media")]
mod fusion_style;
