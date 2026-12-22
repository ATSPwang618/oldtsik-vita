//! Owned, bounded pure paint records from the real Media/App callsites. No VM,
//! clock, input or audio action is replayed; only the observed drawing is stored.
use super::{ImageFilter, ImageUpload, PaintFrame, TextureUpload};
use crate::{ui::Rect, ui_motion::Frame};
const MAX_OPS: usize = 65536;
const MAX_TEXT_BYTES: usize = 4 * 1024 * 1024;
#[derive(Clone, Debug)]
pub enum PaintOp {
    Video,
    Clear((i32, i32, i32)),
    Rect(Rect, (i32, i32, i32, i32)),
    Line(i32, i32, i32, (i32, i32, i32, i32)),
    Text {
        text: String,
        x: i32,
        y: i32,
        size: i32,
        face: i32,
        color: (i32, i32, i32),
    },
    Baseline {
        text: String,
        pos: (i32, i32),
        font: (i32, i32),
        color: (i32, i32, i32),
    },
    Title {
        text: String,
        x: i32,
        y: i32,
        size: i32,
        face: i32,
    },
    Story {
        text: String,
        pos: (i32, i32),
        font: (i32, i32),
        color: (i32, i32, i32),
        outline: i32,
        alpha: i32,
    },
    Image {
        path: String,
        rect: Rect,
        alpha: i32,
        mode: i32,
    },
    Stage {
        path: String,
        rect: Rect,
        mode: i32,
        luma: i32,
    },
    Filter(Option<(i32, i32, i32)>, (i32, i32, i32)),
    Clip(Option<Rect>),
    Button(i32, i32, i32),
    Cursor(Rect, i32, bool),
    Veil(i32),
    Record(i32, i32, i32),
    UiBegin {
        changed: bool,
        modal: bool,
    },
    UiEnd {
        frame: Frame,
        artwork: Option<(String, Rect)>,
    },
    Width {
        text: String,
        size: i32,
        face: i32,
        story: bool,
        value: i32,
    },
    Midline {
        text: String,
        size: i32,
        face: i32,
        value: i32,
    },
    TransitionBegin,
    TransitionNew,
    TransitionDissolve(f64),
    TransitionScroll {
        offset: (i32, i32),
        pillars: Option<u8>,
        full: (bool, bool),
    },
    TransitionMask {
        horizontal: bool,
        pillars: Option<u8>,
        coverage: Box<[u8; 960]>,
    },
    TransitionEnd,
    Shake(i32, i32),
    Present,
    Unsupported(&'static str),
}
impl PaintOp {
    fn bytes(&self) -> usize {
        std::mem::size_of::<Self>().saturating_add(match self {
            Self::Text { text, .. }
            | Self::Baseline { text, .. }
            | Self::Title { text, .. }
            | Self::Story { text, .. }
            | Self::Width { text, .. }
            | Self::Midline { text, .. } => text.capacity(),
            Self::Image { path, .. } | Self::Stage { path, .. } => path.capacity(),
            Self::UiEnd {
                artwork: Some((path, _)),
                ..
            } => path.capacity(),
            Self::TransitionMask { .. } => 960,
            _ => 0,
        })
    }
    pub(crate) fn apply<T: TextureUpload, I: ImageUpload>(
        &self,
        p: &mut PaintFrame<'_, '_, '_, T, I>,
    ) -> Result<(), String> {
        match self {
            Self::Video => p.video_frame(),
            Self::Clear(c) => p.ui().clear(*c),
            Self::Rect(r, c) => p.ui().rect(r.x, r.y, r.w, r.h, *c),
            Self::Line(x, y, w, c) => p.ui().line(*x, *y, *w, *c),
            Self::Text {
                text,
                x,
                y,
                size,
                face,
                color,
            } => p.ui().text(text, *x, *y, *size, *face, *color),
            Self::Baseline {
                text,
                pos,
                font,
                color,
            } => p.ui().baseline_text(text, *pos, *font, *color),
            Self::Title {
                text,
                x,
                y,
                size,
                face,
            } => p.ui().title_highlight(text, *x, *y, *size, *face),
            Self::Story {
                text,
                pos,
                font,
                color,
                outline,
                alpha,
            } => p
                .ui()
                .story_glyph(text, *pos, *font, *color, *outline, *alpha),
            Self::Image {
                path,
                rect,
                alpha,
                mode,
            } => p.image(path, *rect, *alpha, *mode),
            Self::Stage {
                path,
                rect,
                mode,
                luma,
            } => {
                let actual = p.stage_image(path, *rect, *mode)?;
                if actual != *luma {
                    Err(format!(
                        "Native stage luma differs for {path}: {actual} != {luma}"
                    ))
                } else {
                    Ok(())
                }
            }
            Self::Filter(mono, ambient) => {
                let convert = |c: (i32, i32, i32)| -> Result<[u8; 3], String> {
                    if [c.0, c.1, c.2].iter().any(|n| !(0..=255).contains(n)) {
                        return Err("Paint filter outside byte range".into());
                    }
                    Ok([c.0 as u8, c.1 as u8, c.2 as u8])
                };
                p.filter(ImageFilter {
                    mono: mono.map(convert).transpose()?,
                    ambient: convert(*ambient)?,
                });
                Ok(())
            }
            Self::Clip(r) => p.ui().clip(*r),
            Self::Button(icon, x, y) => {
                if p.button_icon(*icon, *x, *y)? {
                    Ok(())
                } else {
                    Err("Captured button atlas cannot replay".into())
                }
            }
            Self::Cursor(r, frame, turning) => {
                if p.wait_cursor(*r, *frame, *turning)? {
                    Ok(())
                } else {
                    Err("Captured cursor cannot replay".into())
                }
            }
            Self::Veil(a) => p.reading_veil(*a),
            Self::Record(x, y, r) => p.record(*x, *y, *r),
            Self::Width {
                text,
                size,
                face,
                story,
                value,
            } => {
                let actual = if *story {
                    let mut chars = text.chars();
                    let ch = chars.next().ok_or("Empty story measure")?;
                    if chars.next().is_some() {
                        return Err("Story measure is not one scalar".into());
                    }
                    p.ui().story_width(ch, *size, *face)?
                } else {
                    p.ui().width(text, *size, *face)?
                };
                if actual != *value {
                    Err(format!("Native width mismatch: {text:?} size={size} face={face} story={story}: {actual} != {value}"))
                } else {
                    Ok(())
                }
            }
            Self::Midline {
                text,
                size,
                face,
                value,
            } => {
                let actual = p.ui().text_midline(text, *size, *face)?;
                if actual != *value {
                    Err(format!("Native midline mismatch: {text:?} size={size} face={face}: {actual} != {value}"))
                } else {
                    Ok(())
                }
            }
            Self::UiBegin { .. } | Self::UiEnd { .. } => Ok(()),
            Self::TransitionBegin
            | Self::TransitionNew
            | Self::TransitionDissolve(_)
            | Self::TransitionScroll { .. }
            | Self::TransitionMask { .. }
            | Self::TransitionEnd
            | Self::Shake(..)
            | Self::Present => Err("Story submission boundary requires render_sequence".into()),
            Self::Unsupported(name) => {
                Err(format!("Native paint replay does not yet implement {name}"))
            }
        }
    }
}
#[derive(Debug, Default)]
pub struct PaintTape {
    operations: Vec<PaintOp>,
    bytes: usize,
    failure: Option<String>,
}
impl PaintTape {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(error) = &self.failure {
            Err(error.clone())
        } else {
            Ok(())
        }
    }
    pub fn operations(&self) -> &[PaintOp] {
        &self.operations
    }
    pub fn bytes(&self) -> usize {
        self.bytes
    }
    pub fn push(&mut self, op: PaintOp) -> Result<(), String> {
        if let Some(e) = &self.failure {
            return Err(e.clone());
        }
        let bytes = op.bytes();
        if self.operations.len() >= MAX_OPS || bytes > MAX_TEXT_BYTES - self.bytes {
            let e = "Paint record exceeds bounded operation/string budget".to_owned();
            self.failure = Some(e.clone());
            return Err(e);
        }
        self.bytes += bytes;
        self.operations.push(op);
        Ok(())
    }
    #[cfg(feature = "media")]
    pub(crate) fn fail(&mut self, error: String) {
        self.failure.get_or_insert(error);
    }
    #[cfg(any(feature = "media", feature = "native-frontend"))]
    pub(crate) fn finish(self) -> Result<Self, String> {
        if let Some(e) = &self.failure {
            Err(e.clone())
        } else {
            Ok(self)
        }
    }
}
