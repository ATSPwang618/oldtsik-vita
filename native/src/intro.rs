//! Startup artwork is bundled with the self-use Vita package, not game data.
use crate::platform::Media;

pub const VITA_LOGOS: [&str; 4] = [
    "app0:thanks/logo-1.png",
    "app0:thanks/logo-2.png",
    "app0:thanks/logo-3.png",
    "app0:thanks/logo-4.png",
];
const FADE_MS: u32 = 1_000;
const HOLD_MS: u32 = 2_000;
const SLIDE_MS: u32 = FADE_MS * 2 + HOLD_MS;

fn frame(elapsed: u32) -> Option<(usize, i32)> {
    let index = (elapsed / SLIDE_MS) as usize;
    if index >= VITA_LOGOS.len() {
        return None;
    }
    let local = elapsed % SLIDE_MS;
    let level = local.min(SLIDE_MS - local).min(FADE_MS);
    Some((index, ((level * 255 + FADE_MS / 2) / FADE_MS) as i32))
}

/// Returns false if the app is closed during the intro. Other input is consumed
/// so it cannot accidentally activate anything on the title screen.
pub fn play(media: &Media, logos: [&str; 4]) -> Result<bool, String> {
    media.clear((0, 0, 0));
    media.present();
    media.check_error()?;
    // Decode and cache the four small textures before starting the clock.
    for path in logos {
        media.image(path, 0, 0, 960, 544, 0, 1)?;
    }
    let mut started = media.ticks();
    let mut suspended_at: Option<u32> = None;
    loop {
        for _ in 0..32 {
            match media.poll().0 {
                0 => break,
                13 => return Ok(false),
                15 if suspended_at.is_none() => suspended_at = Some(media.ticks()),
                16 => {
                    if let Some(paused) = suspended_at.take() {
                        started = started.wrapping_add(media.ticks().wrapping_sub(paused));
                    }
                }
                _ => {}
            }
        }
        if suspended_at.is_some() {
            media.delay(16);
            continue;
        }
        let Some((index, alpha)) = frame(media.ticks().wrapping_sub(started)) else {
            return Ok(true);
        };
        media.clear((0, 0, 0));
        media.image(logos[index], 0, 0, 960, 544, alpha, 1)?;
        media.present();
        media.check_error()?;
        media.delay(8);
    }
}

#[cfg(test)]
mod tests {
    use super::frame;

    #[test]
    fn each_logo_fades_in_holds_and_fades_out_in_numbered_order() {
        for index in 0..4 {
            let start = index as u32 * 4_000;
            for (ms, alpha) in [
                (0, 0),
                (500, 128),
                (1_000, 255),
                (2_999, 255),
                (3_000, 255),
                (3_500, 128),
                (3_999, 0),
            ] {
                assert_eq!(
                    frame(start + ms),
                    Some((index, alpha)),
                    "logo {}, t={ms}",
                    index + 1
                );
            }
        }
        assert_eq!(frame(16_000), None);
    }
}
