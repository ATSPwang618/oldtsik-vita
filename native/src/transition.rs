//! Reference duration contract; pixel/timing equivalence still requires renderer comparison.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Deferred,
    Cut,
    Dissolve,
    Shutter,
    Curtain,
    Scroll,
    Flash,
}
#[derive(Debug, Clone, Copy)]
pub struct Transition {
    pub kind: Kind,
    pub seconds: f64,
}
impl Transition {
    pub fn parse(name: &str) -> Result<Self, String> {
        let (kind, seconds) = match name {
            "waitdisp" => (Kind::Deferred, 0.0),
            "nowaitdisp" => (Kind::Cut, 0.05),
            "crossfade_fst" => (Kind::Dissolve, 0.28),
            "crossfade_mid" => (Kind::Dissolve, 0.60),
            "crossfade_slw" => (Kind::Dissolve, 1.25),
            "flash_red" | "flash_white" => (Kind::Flash, 0.36),
            "flash_black" => (Kind::Flash, 0.50),
            "flash_blue" => (Kind::Flash, 0.33),
            _ => {
                let (base, speed) = name
                    .rsplit_once('_')
                    .ok_or_else(|| format!("Unknown transition {name}"))?;
                if !base.starts_with(['l', 'r', 't', 'b']) {
                    return Err(format!("Unknown transition {name}"));
                }
                let index = match speed {
                    "fst" => 0,
                    "mid" => 1,
                    "slw" => 2,
                    _ => return Err(format!("Unknown transition {name}")),
                };
                let family = &base[1..];
                match family {
                    "shutter" => (Kind::Shutter, [0.35, 0.65, 1.20][index]),
                    "cartain" => (Kind::Curtain, [0.40, 0.75, 1.35][index]),
                    "scroll" => (Kind::Scroll, [0.35, 0.65, 1.10][index]),
                    _ => return Err(format!("Unknown transition {name}")),
                }
            }
        };
        Ok(Self { kind, seconds })
    }
}

#[cfg(feature = "frontend")]
const MASK_ASSET: &str = "gui/transitions/bands-v1.bin";

#[cfg(feature = "frontend")]
pub(crate) struct DirectionalMask {
    pub horizontal: bool,
    four_by_three: bool,
    reverse: bool,
    seconds: f64,
    samples: Vec<f64>,
}

#[cfg(feature = "frontend")]
impl DirectionalMask {
    pub fn load(
        data: &crate::pak::Data,
        name: &str,
        transition: Transition,
        four_by_three: bool,
    ) -> Result<Option<Self>, String> {
        let family = match transition.kind {
            Kind::Shutter => 0,
            Kind::Curtain => 4920,
            _ => return Ok(None),
        };
        let horizontal = name.starts_with(['l', 'r']);
        let reverse = name.starts_with(['r', 'b']);
        let (offset, source_len, target_len) = match (horizontal, four_by_three) {
            (true, false) => (0, 1920, 960),
            (true, true) => (1920, 1920, 960),
            (false, true) => (3840, 1080, 540),
            (false, false) => (3840, 1080, 544),
        };
        const SIZE: usize = 8 + 2 * (2 * 1920 + 1080);
        let pack = data
            .read(MASK_ASSET, SIZE as u64)
            .map_err(|err| format!("Cannot read {MASK_ASSET}: {err}; regenerate the data pack"))?;
        if pack.len() != SIZE || &pack[..8] != b"BGMSK01\0" {
            return Err(format!("Invalid transition mask pack: {MASK_ASSET}"));
        }
        let red = &pack[8 + family + offset..8 + family + offset + source_len];
        // Linear sample of red at target pixel centers. In 4:3 vertical mode the
        // 1080-high mask is mapped onto y=2..542 (the 720x540 playfield).
        let samples = (0..target_len)
            .map(|i| {
                let pos = ((i as f64 + 0.5) * source_len as f64 / target_len as f64 - 0.5)
                    .clamp(0.0, source_len as f64 - 1.0);
                let lo = pos as usize;
                let hi = (lo + 1).min(source_len - 1);
                let red = red[lo] as f64 + (red[hi] as f64 - red[lo] as f64) * pos.fract();
                red / 255.0
            })
            .collect();
        Ok(Some(Self {
            horizontal,
            four_by_three,
            reverse,
            seconds: transition.seconds,
            samples,
        }))
    }

    pub fn frame(&self, progress: f64, coverage: &mut [u8; 960]) -> Option<u8> {
        let p = progress.clamp(0.0, 1.0);
        let offset = (1.0 + 8.0 / 256.0) * p - 1.0;
        let origin = if self.four_by_three && !self.horizontal {
            2
        } else {
            0
        };
        for (out, &red) in coverage[origin..].iter_mut().zip(&self.samples) {
            let mask = if self.reverse { 1.0 - red } else { red };
            *out = (255.0 * ((mask + offset) * (256.0 / 8.0)).clamp(0.0, 1.0)).round() as u8;
        }
        pillar_alpha(self.four_by_three, self.seconds, p)
    }
}

#[cfg(feature = "frontend")]
fn pillar_alpha(four_by_three: bool, seconds: f64, progress: f64) -> Option<u8> {
    four_by_three.then(|| (255.0 * (progress * seconds / seconds.min(0.35)).min(1.0)).round() as u8)
}

#[cfg(feature = "frontend")]
pub(crate) fn scroll_frame(
    name: &str,
    seconds: f64,
    four_by_three: bool,
    progress: f64,
) -> ((i32, i32), Option<u8>) {
    let p = progress.clamp(0.0, 1.0);
    let h = if four_by_three { 540 } else { 544 };
    // PushMove interpolates blit positions with Python's round. Use one shared
    // split so the outgoing/incoming master rectangles neither gap nor overlap.
    let displacement = |extent: i32, positive: bool| {
        if positive {
            (p * f64::from(extent)).round_ties_even() as i32
        } else {
            ((1.0 - p) * f64::from(extent)).round_ties_even() as i32 - extent
        }
    };
    let offset = match name.as_bytes().first() {
        Some(b'l') => (displacement(960, false), 0),
        Some(b'r') => (displacement(960, true), 0),
        Some(b't') => (0, displacement(h, false)),
        Some(b'b') => (0, displacement(h, true)),
        _ => unreachable!("scroll direction was validated"),
    };
    (offset, pillar_alpha(four_by_three, seconds, p))
}

/// One easing boundary in master coordinates, not a repeated mask.
#[cfg(feature = "frontend")]
pub(crate) fn sweep_frame(
    name: &str,
    four_by_three: bool,
    progress: f64,
    coverage: &mut [u8; 960],
) -> (bool, Option<u8>) {
    let horizontal = name.starts_with(['l', 'r']);
    let reverse = name.starts_with(['r', 'b']);
    let (start, len) = match (horizontal, four_by_three) {
        (true, true) => (120, 720),
        (false, true) => (2, 540),
        (true, false) => (0, 960),
        (false, false) => (0, 544),
    };
    let p = progress.clamp(0., 1.);
    let eased = p * p * (3. - 2. * p);
    // 52–84 px feather, quantized to 32 coverage levels to bound draw calls.
    let feather = (len as f64 * 0.105).clamp(52., 84.);
    let edge = eased * (len as f64 + feather) - feather / 2.;
    for (i, alpha) in coverage[start..start + len].iter_mut().enumerate() {
        let x = if reverse { len - 1 - i } else { i };
        let t = ((edge - x as f64 - 0.5) / feather + 0.5).clamp(0., 1.);
        let step = (t * t * (3. - 2. * t) * 32.).round() as u16;
        *alpha = ((step * 255 + 16) / 32) as u8;
    }
    (
        horizontal,
        four_by_three.then(|| (eased * 255.).round() as u8),
    )
}
