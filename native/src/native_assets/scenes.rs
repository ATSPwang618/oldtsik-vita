//! Offscreen story snapshot ownership and the existing Media transition rules.
//! Captures submit immediately while ReadyPaintFrame retains source textures;
//! later animation replays pixels in scene targets, never stale atlas UVs.
use crate::render2d::{Blend, Color, Encoder, Filter, Rect, TextureId};
const MASTER: Rect = Rect::new(0.0, 0.0, 960.0, 544.0);
const CENTER: Rect = Rect::new(120.0, 2.0, 720.0, 540.0);
const BORDER: [Rect; 4] = [
    Rect::new(0.0, 0.0, 120.0, 544.0),
    Rect::new(840.0, 0.0, 120.0, 544.0),
    Rect::new(120.0, 0.0, 720.0, 2.0),
    Rect::new(120.0, 542.0, 720.0, 2.0),
];
pub trait SceneDevice {
    type Target;
    fn target(&self) -> Result<Self::Target, String>;
    fn id(target: &Self::Target) -> TextureId;
    /// Backend must keep submitted source reads alive/fenced on update/drop.
    fn draw(
        &self,
        commands: &Encoder,
        target: Option<&Self::Target>,
        clear: Color,
    ) -> Result<(), String>;
}
/// Explicit completed-frame readback, never implicit per-frame GPU synchronization.
pub trait ReadbackDevice: PresentDevice {
    fn screenshot_png(&self) -> Result<Vec<u8>, String>;
}
#[cfg(all(target_os = "vita", feature = "native-gxm"))]
impl ReadbackDevice for super::GxmUpload {
    fn screenshot_png(&self) -> Result<Vec<u8>, String> {
        let ((width, height), rgba) = self.0.read_rgba(None)?;
        super::Png {
            width,
            height,
            rgba,
        }
        .encode()
    }
}
pub trait PresentDevice: SceneDevice {
    fn present(&self) -> Result<(), String>;
}
#[cfg(all(target_os = "vita", feature = "native-gxm"))]
impl PresentDevice for super::GxmUpload {
    fn present(&self) -> Result<(), String> {
        self.0.present()
    }
}
#[derive(Clone, Copy)]
pub enum SceneSlot {
    Old,
    New,
}
struct Capture<T> {
    target: T,
    valid: bool,
}
pub struct Scenes<R: SceneDevice> {
    device: R,
    old: Option<Capture<R::Target>>,
    new: Option<Capture<R::Target>>,
    commands: Encoder,
}
impl<R: SceneDevice> Scenes<R> {
    pub fn new(device: R) -> Self {
        Self {
            device,
            old: None,
            new: None,
            commands: Encoder::new(960, 544).expect("fixed master dimensions"),
        }
    }
    pub fn capture(
        &mut self,
        slot: SceneSlot,
        commands: &Encoder,
        clear: Color,
    ) -> Result<(), String> {
        if commands.dimensions() != (960, 544) {
            return Err("Scene capture must use master dimensions".into());
        }
        let dest = match slot {
            SceneSlot::Old => &mut self.old,
            SceneSlot::New => &mut self.new,
        };
        if dest.is_none() {
            *dest = Some(Capture {
                target: self.device.target()?,
                valid: false,
            });
        }
        let dest = dest.as_mut().unwrap();
        dest.valid = false;
        self.device.draw(commands, Some(&dest.target), clear)?;
        dest.valid = true;
        Ok(())
    }
    fn begin(&mut self) -> Result<(TextureId, TextureId), String> {
        let old = self
            .old
            .as_ref()
            .filter(|s| s.valid)
            .ok_or("Outgoing scene not captured")?;
        let new = self
            .new
            .as_ref()
            .filter(|s| s.valid)
            .ok_or("Incoming scene not captured")?;
        self.commands.clear_commands();
        Ok((R::id(&old.target), R::id(&new.target)))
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
            .map_err(|e| format!("Scene encode {e:?}"))
    }
    fn border(
        &mut self,
        old: TextureId,
        new: TextureId,
        alpha: u8,
        copy_old: bool,
    ) -> Result<(), String> {
        for rect in BORDER {
            if copy_old {
                self.layer(old, rect, rect, 255)?;
            }
            self.layer(new, rect, rect, alpha)?;
        }
        Ok(())
    }
    /// Rebuild this frame with extra flash/live-NVL geometry while source handles
    /// are pinned by its ReadyPaintFrame. Next composition resets this encoder.
    pub fn overlay(&mut self, commands: &Encoder) -> Result<(), String> {
        self.commands
            .append(commands)
            .map_err(|e| format!("Scene overlay {e:?}"))?;
        let result = self.submit();
        // Never retain glyph/image references after the caller drops its frame.
        self.commands.clear_commands();
        result
    }
    fn submit(&self) -> Result<(), String> {
        self.device
            .draw(&self.commands, None, Color::rgba(0, 0, 0, 255))
    }
    pub fn dissolve(&mut self, progress: f64) -> Result<(), String> {
        if !progress.is_finite() {
            return Err("Non-finite scene transition progress".into());
        }
        let (old, new) = self.begin()?;
        self.layer(old, MASTER, MASTER, 255)?;
        self.layer(
            new,
            MASTER,
            MASTER,
            (255.0 * progress.clamp(0.0, 1.0)) as u8,
        )?;
        self.submit()
    }
    pub fn mask(
        &mut self,
        horizontal: bool,
        pillars_alpha: Option<u8>,
        coverage: &[u8; 960],
    ) -> Result<(), String> {
        let (old, new) = self.begin()?;
        self.layer(old, MASTER, MASTER, 255)?;
        let center = if let Some(alpha) = pillars_alpha {
            self.border(old, new, alpha, false)?;
            CENTER
        } else {
            MASTER
        };
        let first = if horizontal {
            center.x as usize
        } else {
            center.y as usize
        };
        let end = first
            + if horizontal {
                center.w as usize
            } else {
                center.h as usize
            };
        let mut i = first;
        while i < end {
            let mut j = i + 1;
            while j < end && coverage[j] == coverage[i] {
                j += 1;
            }
            let rect = if horizontal {
                Rect::new(i as f32, center.y, (j - i) as f32, center.h)
            } else {
                Rect::new(center.x, i as f32, center.w, (j - i) as f32)
            };
            self.layer(new, rect, rect, coverage[i])?;
            i = j;
        }
        self.submit()
    }
    pub fn scroll(
        &mut self,
        offset: (i32, i32),
        pillars_alpha: Option<u8>,
        full_master: (bool, bool),
    ) -> Result<(), String> {
        if !(-960..=960).contains(&offset.0) || !(-544..=544).contains(&offset.1) {
            return Err("Scene scroll exceeds one master extent".into());
        }
        let (old, new) = self.begin()?;
        let mut master = MASTER;
        let mut old_src = MASTER;
        let mut new_src = MASTER;
        if let Some(alpha) = pillars_alpha {
            self.border(old, new, alpha, true)?;
            self.commands
                .set_clip(Some(CENTER))
                .map_err(|e| format!("Scene clip {e:?}"))?;
            master.y = 2.0;
            master.h = 540.0;
            old_src = if full_master.0 { master } else { CENTER };
            new_src = if full_master.1 { master } else { CENTER };
        }
        let (dx, dy) = (offset.0 as f32, offset.1 as f32);
        self.layer(
            old,
            old_src,
            Rect::new(old_src.x + dx, old_src.y + dy, old_src.w, old_src.h),
            255,
        )?;
        if offset != (0, 0) {
            let x = new_src.x
                + dx
                + if dx < 0.0 {
                    master.w
                } else if dx > 0.0 {
                    -master.w
                } else {
                    0.0
                };
            let y = new_src.y
                + dy
                + if dy < 0.0 {
                    master.h
                } else if dy > 0.0 {
                    -master.h
                } else {
                    0.0
                };
            self.layer(new, new_src, Rect::new(x, y, new_src.w, new_src.h), 255)?;
        }
        self.commands
            .set_clip(None)
            .map_err(|e| format!("Scene clip {e:?}"))?;
        self.submit()
    }
    pub fn shake(&mut self, x: i32, y: i32) -> Result<(), String> {
        let new = R::id(
            &self
                .new
                .as_ref()
                .filter(|s| s.valid)
                .ok_or("Incoming scene not captured")?
                .target,
        );
        self.commands.clear_commands();
        self.layer(
            new,
            MASTER,
            Rect::new(x as f32, y as f32, 960.0, 544.0),
            255,
        )?;
        self.submit()
    }
    /// Release before entering UI snapshot mode to avoid keeping redundant
    /// full-resolution color+depth targets alive with the three UI targets.
    pub fn release(&mut self) {
        self.old = None;
        self.new = None;
        self.commands.clear_commands();
    }
}
#[cfg(all(target_os = "vita", feature = "native-gxm"))]
impl SceneDevice for super::GxmUpload {
    type Target = crate::native_gxm::Texture;
    fn target(&self) -> Result<Self::Target, String> {
        self.0.target(960, 544)
    }
    fn id(target: &Self::Target) -> TextureId {
        target.id()
    }
    fn draw(
        &self,
        commands: &Encoder,
        target: Option<&Self::Target>,
        clear: Color,
    ) -> Result<(), String> {
        self.0.draw(commands, target, clear)
    }
}
