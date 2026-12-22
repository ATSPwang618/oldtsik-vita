//! Six bounded streaming voices. All decoder/mixer mutations stay on the audio
//! worker; no GPU/UI locks and no unbounded PCM cache. Output is stereo S16/48kHz.
use super::Decoder;
pub const RATE: u32 = 48000;
pub const FRAMES: usize = 512;
#[derive(Clone, Copy, Debug)]
pub enum Loop {
    Music,
    Ambient,
}
#[derive(Clone, Debug, Default)]
pub struct TrackState {
    pub path: Option<String>,
    pub active: bool,
    pub paused: bool,
    pub position: f64,
    pub duration: Option<f64>,
}
#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub music: TrackState,
    pub ambient: TrackState,
    pub effects: usize,
}
struct Voice {
    decoder: Decoder,
    path: Option<String>,
    looped: bool,
    paused: bool,
    active: bool,
    a: [f32; 2],
    b: [f32; 2],
    phase: u64,
    output_frames: u64,
    base: f64,
    fade_total: u64,
    fade_left: u64,
    fade_out: bool,
    tail: bool,
}
impl Voice {
    fn new(
        mut decoder: Decoder,
        path: Option<String>,
        looped: bool,
        fade: u32,
    ) -> Result<Self, String> {
        let a = decoder.next_frame()?.ok_or("Empty audio track")?;
        let next = decoder.next_frame()?;
        let tail = next.is_none() && !looped;
        let b = match next {
            Some(value) => value,
            None if looped => {
                decoder.seek(0.0)?;
                decoder.next_frame()?.ok_or("Empty looping audio")?
            }
            None => a,
        };
        let fade_total = fade as u64 * RATE as u64 / 1000;
        Ok(Self {
            decoder,
            path,
            looped,
            paused: false,
            active: true,
            a,
            b,
            phase: 0,
            output_frames: 0,
            base: 0.0,
            fade_total,
            fade_left: fade_total,
            fade_out: false,
            tail,
        })
    }
    fn source(&mut self) -> Result<Option<[f32; 2]>, String> {
        if let Some(frame) = self.decoder.next_frame()? {
            return Ok(Some(frame));
        }
        if !self.looped {
            return Ok(None);
        }
        self.decoder.seek(0.0)?;
        self.decoder
            .next_frame()?
            .map(Some)
            .ok_or_else(|| "Empty looping audio".into())
    }
    fn sample(&mut self) -> Result<[f32; 2], String> {
        if self.paused || !self.active {
            return Ok([0.0; 2]);
        }
        let ratio = self.phase as f32 / RATE as f32;
        let fade = if self.fade_total == 0 {
            1.0
        } else {
            let left = self.fade_left as f32 / self.fade_total as f32;
            if self.fade_out {
                left
            } else {
                1.0 - left
            }
        };
        let value = std::array::from_fn(|c| (self.a[c] + (self.b[c] - self.a[c]) * ratio) * fade);
        self.phase += self.decoder.sample_rate() as u64;
        self.output_frames += 1;
        while self.phase >= RATE as u64 {
            self.phase -= RATE as u64;
            if self.tail {
                self.active = false;
                break;
            }
            self.a = self.b;
            if let Some(next) = self.source()? {
                self.b = next;
            } else {
                self.b = self.a;
                self.tail = true;
            }
        }
        if self.fade_left > 0 {
            self.fade_left -= 1;
            if self.fade_left == 0 && self.fade_out {
                self.active = false;
            }
        }
        Ok(value)
    }
    fn seek(&mut self, seconds: f64) -> Result<(), String> {
        self.decoder.seek(seconds)?;
        let a = self
            .decoder
            .next_frame()?
            .ok_or("Seek reached empty audio")?;
        let b = self.decoder.next_frame()?.unwrap_or(a);
        self.a = a;
        self.b = b;
        self.phase = 0;
        self.tail = false;
        self.active = true;
        self.output_frames = 0;
        self.base = self
            .decoder
            .duration()
            .map_or(seconds, |duration| seconds % duration);
        Ok(())
    }
    fn state(&self, focus: bool) -> TrackState {
        let mut position = self.base + self.output_frames as f64 / RATE as f64;
        if self.looped {
            if let Some(duration) = self.decoder.duration() {
                position %= duration;
            }
        }
        TrackState {
            path: self.path.clone().filter(|_| self.active),
            active: self.active,
            paused: self.paused || focus,
            position,
            duration: self.decoder.duration(),
        }
    }
}
pub struct Mixer {
    music: Option<Voice>,
    ambient: Option<Voice>,
    effects: [Option<Voice>; 4],
    next_effect: usize,
    music_volume: f32,
    sound_volume: f32,
    focus: bool,
}
impl Default for Mixer {
    fn default() -> Self {
        Self {
            music: None,
            ambient: None,
            effects: std::array::from_fn(|_| None),
            next_effect: 0,
            music_volume: 1.0,
            sound_volume: 1.0,
            focus: false,
        }
    }
}
impl Mixer {
    fn slot(&mut self, kind: Loop) -> &mut Option<Voice> {
        match kind {
            Loop::Music => &mut self.music,
            Loop::Ambient => &mut self.ambient,
        }
    }
    pub fn play_loop(
        &mut self,
        kind: Loop,
        path: String,
        decoder: Decoder,
        fade_ms: u32,
    ) -> Result<(), String> {
        if path.is_empty() || path.len() > 2048 || fade_ms > 86400000 {
            return Err("Invalid audio loop path/fade".into());
        }
        let slot = self.slot(kind);
        if slot
            .as_ref()
            .is_some_and(|v| v.active && v.path.as_ref() == Some(&path))
        {
            return Ok(());
        }
        // Prepare before replacing working voice so a failed decode cannot erase it.
        let voice = Voice::new(decoder, Some(path), true, fade_ms)?;
        *slot = Some(voice);
        Ok(())
    }
    pub fn stop_loop(&mut self, kind: Loop, fade_ms: u32) -> Result<(), String> {
        if fade_ms > 86400000 {
            return Err("Audio stop fade exceeds limit".into());
        }
        let slot = self.slot(kind);
        if fade_ms == 0 {
            *slot = None;
        } else if let Some(v) = slot.as_mut().filter(|v| v.path.is_some()) {
            v.path = None;
            v.fade_total = fade_ms as u64 * RATE as u64 / 1000;
            v.fade_left = v.fade_total;
            v.fade_out = true;
        }
        Ok(())
    }
    pub fn effect(&mut self, decoder: Decoder) -> Result<(), String> {
        let voice = Voice::new(decoder, None, false, 0)?;
        let slot = self
            .effects
            .iter()
            .position(|v| v.as_ref().is_none_or(|v| !v.active))
            .unwrap_or_else(|| {
                let n = self.next_effect % 4;
                self.next_effect = self.next_effect.wrapping_add(1);
                n
            });
        self.effects[slot] = Some(voice);
        Ok(())
    }
    pub fn seek(&mut self, kind: Loop, seconds: f64) -> Result<(), String> {
        let voice = self
            .slot(kind)
            .as_mut()
            .filter(|v| v.active && v.path.is_some())
            .ok_or("No active audio loop")?;
        voice.seek(seconds)?;
        if matches!(kind, Loop::Ambient) {
            voice.paused = false;
            voice.fade_total = 0;
            voice.fade_left = 0;
            voice.fade_out = false;
        }
        Ok(())
    }
    pub fn pause_ambient(&mut self, pause: bool) {
        if let Some(v) = &mut self.ambient {
            v.paused = pause;
        }
    }
    pub fn focus(&mut self, resume: bool) {
        self.focus = !resume;
    }
    pub fn control(&mut self, code: i32, value: f64) -> Result<(), String> {
        if !value.is_finite() {
            return Err("Non-finite audio control".into());
        }
        match code {
            0 | 1 => {
                if !(0.0..=1.0).contains(&value) {
                    return Err("Audio volume outside0..1".into());
                }
                if code == 0 {
                    self.music_volume = value as f32;
                } else {
                    self.sound_volume = value as f32;
                }
            }
            2 | 3 => {
                if let Some(v) = &mut self.music {
                    v.paused = code == 2;
                }
            }
            4 => self.seek(Loop::Music, value)?,
            5 => self.effects = std::array::from_fn(|_| None),
            6 | 7 => {
                if let Some(v) = &mut self.ambient {
                    v.paused = code == 6;
                }
                for v in self.effects.iter_mut().flatten() {
                    v.paused = code == 6;
                }
            }
            _ => return Err("Unknown native audio control".into()),
        }
        Ok(())
    }
    pub fn restore(
        &mut self,
        music: Option<(String, Decoder)>,
        ambient: Option<(String, Decoder)>,
        mp: Option<f64>,
        ap: Option<f64>,
    ) -> Result<(), String> {
        if [mp, ap]
            .into_iter()
            .flatten()
            .any(|n| !n.is_finite() || !(0.0..=86400.0).contains(&n))
        {
            return Err("Invalid restored audio position".into());
        }
        let prepare = |source: Option<(String, Decoder)>,
                       position: Option<f64>|
         -> Result<Option<Voice>, String> {
            source
                .map(|(path, decoder)| {
                    let mut voice = Voice::new(decoder, Some(path), true, 0)?;
                    if let Some(pos) = position {
                        voice.seek(pos)?;
                    }
                    Ok(voice)
                })
                .transpose()
        };
        let music = prepare(music, mp)?;
        let ambient = prepare(ambient, ap)?;
        self.music = music;
        self.ambient = ambient;
        Ok(())
    }
    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            music: self
                .music
                .as_ref()
                .map_or_else(TrackState::default, |v| v.state(self.focus)),
            ambient: self
                .ambient
                .as_ref()
                .map_or_else(TrackState::default, |v| v.state(self.focus)),
            effects: self.effects.iter().flatten().filter(|v| v.active).count(),
        }
    }
    pub fn render(&mut self, pcm: &mut [i16]) -> Result<(), String> {
        if !pcm.len().is_multiple_of(2) || pcm.len() > FRAMES * 2 {
            return Err("Invalid native output block".into());
        }
        pcm.fill(0);
        if self.focus {
            return Ok(());
        }
        for out in pcm.as_chunks_mut::<2>().0 {
            let mut mix = [0.0f32; 2];
            for (voice, volume) in std::iter::once((&mut self.music, self.music_volume))
                .chain(std::iter::once((&mut self.ambient, self.sound_volume)))
                .chain(self.effects.iter_mut().map(|v| (v, self.sound_volume)))
            {
                if let Some(v) = voice {
                    let sample = v.sample()?;
                    for c in 0..2 {
                        mix[c] += sample[c] * volume;
                    }
                }
            }
            for c in 0..2 {
                out[c] = (mix[c] * 32768.0).round().clamp(-32768.0, 32767.0) as i16;
            }
        }
        Ok(())
    }
}
