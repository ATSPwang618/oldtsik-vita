//! Three-target existing UI snapshot lifecycle. These targets contain pixels,
//! not retained glyph/image handles, so atlas/LRU recycling cannot corrupt them.
use super::{ImageView, SceneDevice};
use crate::{
    render2d::{Blend, Color, Encoder, Filter, Rect, TextureId},
    ui_motion::{Frame, Style},
};
const FULL: Rect = Rect::new(0.0, 0.0, 960.0, 544.0);
const BAND: Rect = Rect::new(0.0, 80.0, 960.0, 416.0);
pub struct UiCanvas<R: SceneDevice> {
    device: R,
    canvas: Option<R::Target>,
    history: Option<R::Target>,
    from: Option<R::Target>,
    valid: bool,
    captured: bool,
    commands: Encoder,
}
impl<R: SceneDevice> UiCanvas<R> {
    pub fn new(device: R) -> Self {
        Self {
            device,
            canvas: None,
            history: None,
            from: None,
            valid: false,
            captured: false,
            commands: Encoder::new(960, 544).expect("master canvas dimensions"),
        }
    }
    pub fn valid(&self) -> bool {
        self.valid
    }
    fn ensure(&mut self) -> Result<(), String> {
        if self.canvas.is_none() {
            self.canvas = Some(self.device.target()?);
        }
        if self.history.is_none() {
            self.history = Some(self.device.target()?);
        }
        if self.from.is_none() {
            self.from = Some(self.device.target()?);
        }
        Ok(())
    }
    pub fn capture(&mut self, changed: bool, modal: bool, paint: &Encoder) -> Result<(), String> {
        self.captured = false;
        self.ensure()?;
        if changed && self.valid {
            std::mem::swap(&mut self.from, &mut self.history);
        }
        self.commands.clear_commands();
        if modal {
            if self.valid {
                let id = R::id(self.from.as_ref().unwrap());
                self.layer(id, FULL, FULL, 255)?;
            }
            self.commands
                .fill(FULL, Color::rgba(2, 10, 30, 165), Blend::Alpha)
                .map_err(|e| format!("UI dimmer {e:?}"))?;
        }
        self.commands
            .append(paint)
            .map_err(|e| format!("UI capture {e:?}"))?;
        self.device.draw(
            &self.commands,
            self.canvas.as_ref(),
            Color::rgba(6, 22, 76, 255),
        )?;
        self.captured = true;
        Ok(())
    }
    fn layer(&mut self, id: TextureId, src: Rect, dst: Rect, alpha: u8) -> Result<(), String> {
        if alpha == 0 {
            return Ok(());
        }
        self.commands
            .image(
                id,
                (960, 544),
                src,
                dst,
                Color::rgba(255, 255, 255, alpha),
                Blend::Alpha,
                Filter::Nearest,
            )
            .map_err(|e| format!("UI layer {e:?}"))
    }
    pub fn end(
        &mut self,
        frame: Frame,
        artwork: Option<(ImageView, crate::ui::Rect)>,
    ) -> Result<(), String> {
        if !self.captured {
            return Err("UI canvas was not captured successfully".into());
        }
        if !(0..=255).contains(&frame.alpha) {
            return Err("UI alpha out of range".into());
        }
        let a = frame.alpha;
        let canvas = R::id(self.canvas.as_ref().unwrap());
        let from = R::id(self.from.as_ref().unwrap());
        if matches!(frame.style, Style::GalleryOpen | Style::GalleryClose)
            && a > 0
            && a < 255
            && artwork.is_none()
        {
            return Err("Gallery transition requires owned artwork and geometry".into());
        }
        self.commands.clear_commands();
        if !self.valid || a == 255 {
            self.layer(canvas, FULL, FULL, 255)?;
            self.device
                .draw(&self.commands, None, Color::rgba(6, 22, 76, 255))?;
            std::mem::swap(&mut self.history, &mut self.canvas);
            self.valid = true;
            self.captured = false;
            return Ok(());
        }
        if frame.style == Style::Content {
            self.layer(canvas, FULL, FULL, 255)?;
            self.commands
                .set_clip(Some(BAND))
                .map_err(|e| format!("UI clip {e:?}"))?;
            self.layer(from, BAND, BAND, 255)?;
            self.layer(
                canvas,
                BAND,
                Rect::new(frame.offset as f32, 80.0, 960.0, 416.0),
                a as u8,
            )?;
            self.commands
                .set_clip(None)
                .map_err(|e| format!("UI clip {e:?}"))?;
        } else if a == 0 {
            self.layer(from, FULL, FULL, 255)?;
        } else if let Some((image, bounds)) =
            artwork.filter(|_| matches!(frame.style, Style::GalleryOpen | Style::GalleryClose))
        {
            if frame.style == Style::GalleryOpen {
                self.layer(from, FULL, FULL, 255)?;
                self.commands
                    .fill(
                        FULL,
                        Color::rgba(6, 14, 34, (a * 160 / 255) as u8),
                        Blend::Alpha,
                    )
                    .map_err(|e| format!("Gallery dimmer {e:?}"))?;
                self.art(image, bounds, (160 + a * 95 / 255) as u8)?;
                if a > 181 {
                    self.layer(canvas, FULL, FULL, ((a - 181) * 255 / 74) as u8)?;
                }
            } else {
                self.layer(canvas, FULL, FULL, 255)?;
                if a < 86 {
                    self.layer(from, FULL, FULL, ((86 - a) * 255 / 86) as u8)?;
                }
                self.art(image, bounds, (255 - a * a / 255) as u8)?;
            }
        } else {
            self.layer(from, FULL, FULL, 255)?;
            self.layer(canvas, FULL, FULL, a as u8)?;
            if matches!(frame.style, Style::Pause | Style::Resume) && frame.offset != 0 {
                self.commands
                    .set_clip(Some(BAND))
                    .map_err(|e| format!("UI clip {e:?}"))?;
                if frame.style == Style::Resume {
                    self.layer(canvas, BAND, BAND, 255)?;
                    self.layer(
                        from,
                        BAND,
                        Rect::new(0.0, 80.0 + frame.offset as f32, 960.0, 416.0),
                        (255 - a) as u8,
                    )?;
                } else {
                    self.layer(from, BAND, BAND, 255)?;
                    self.layer(
                        canvas,
                        BAND,
                        Rect::new(0.0, 80.0 + frame.offset as f32, 960.0, 416.0),
                        a as u8,
                    )?;
                }
                self.commands
                    .set_clip(None)
                    .map_err(|e| format!("UI clip {e:?}"))?;
            }
        }
        // A failing history draw invalidates it; never animate from partially written data.
        self.valid = false;
        self.device.draw(
            &self.commands,
            self.history.as_ref(),
            Color::rgba(6, 22, 76, 255),
        )?;
        let history = R::id(self.history.as_ref().unwrap());
        self.commands.clear_commands();
        self.layer(history, FULL, FULL, 255)?;
        self.device
            .draw(&self.commands, None, Color::rgba(6, 22, 76, 255))?;
        self.valid = true;
        self.captured = false;
        Ok(())
    }
    fn art(&mut self, image: ImageView, r: crate::ui::Rect, alpha: u8) -> Result<(), String> {
        self.commands
            .image(
                image.id,
                image.size,
                Rect::new(0.0, 0.0, image.size.0 as f32, image.size.1 as f32),
                Rect::new(r.x as f32, r.y as f32, r.w as f32, r.h as f32),
                Color::rgba(255, 255, 255, alpha),
                Blend::Alpha,
                Filter::Nearest,
            )
            .map_err(|e| format!("Gallery artwork {e:?}"))
    }
    pub fn release(&mut self) {
        self.canvas = None;
        self.history = None;
        self.from = None;
        self.valid = false;
        self.captured = false;
        self.commands.clear_commands();
    }
}
