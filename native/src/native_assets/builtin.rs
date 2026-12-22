//! Project-owned UI atlas and exact procedural materials from the current UI.
use super::Png;
#[derive(Clone, Copy, Debug)]
pub enum BuiltinImage {
    Buttons,
    ReadingVeil,
    Record,
}
impl BuiltinImage {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Buttons => "buttons",
            Self::ReadingVeil => "reading-veil",
            Self::Record => "record",
        }
    }
    pub(crate) fn decode(self) -> Result<Png, String> {
        if matches!(self, Self::Buttons) {
            return Png::decode(include_bytes!("../../platform/ui/buttons.png"));
        }
        let (width, height) = if matches!(self, Self::ReadingVeil) {
            (4, 544)
        } else {
            (153, 153)
        };
        let mut rgba = vec![0u8; (width * height * 4) as usize];
        if matches!(self, Self::ReadingVeil) {
            let smooth = |x: f32| {
                let x = x.clamp(0.0, 1.0);
                x * x * (3.0 - 2.0 * x)
            };
            for y in 0..height {
                let strength = (0.74 + 0.26 * smooth(y as f32 / 92.0))
                    * (1.0 - 0.90 * smooth((y as f32 - 260.0) / 284.0));
                for x in 0..width {
                    rgba[((y * width + x) * 4 + 3) as usize] = (255.0 * strength + 0.5) as u8;
                }
            }
        } else {
            for y in 0..height {
                for x in 0..width {
                    let d = (x as f64 - 76.0).hypot(y as f64 - 76.0);
                    let ink = d > 74.0
                        || (d > 20.0 && (d as i32) % 4 == 0)
                        || (d > 16.0 && d < 17.5)
                        || (d > 3.0 && d < 4.2);
                    let c = if ink { [48, 87, 129] } else { [10, 21, 38] };
                    let i = ((y * width + x) * 4) as usize;
                    rgba[i..i + 3].copy_from_slice(&c);
                    rgba[i + 3] = if d <= 75.0 {
                        255
                    } else if d >= 76.0 {
                        0
                    } else {
                        ((76.0 - d) * 255.0) as u8
                    };
                }
            }
        }
        Ok(Png {
            width,
            height,
            rgba,
        })
    }
}
