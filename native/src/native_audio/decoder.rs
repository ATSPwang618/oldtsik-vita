//! Bounded application PCM queue over existing independently seekable PAK slice.
//! Symphonia owns its codec working buffers; no full-file/track PCM allocation.
use crate::pak::{AssetStream, Data};
use symphonia::core::{
    codecs::audio::{AudioDecoder, AudioDecoderOptions},
    common::Limit,
    formats::{probe::Hint, FormatOptions, FormatReader, SeekMode, SeekTo, TrackType},
    io::{MediaSource, MediaSourceStream, MediaSourceStreamOptions},
    meta::MetadataOptions,
    units::{Time, TimeBase},
};
impl MediaSource for AssetStream {
    fn is_seekable(&self) -> bool {
        true
    }
    fn byte_len(&self) -> Option<u64> {
        Some(self.len())
    }
}
const MAX_FRAMES: usize = 65536;
pub struct Decoder {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track: u32,
    rate: u32,
    channels: usize,
    duration: Option<f64>,
    time_base: Option<TimeBase>,
    pcm: Vec<f32>,
    cursor: usize,
    seek_target: Option<u64>,
    preroll: f64,
}
impl Decoder {
    pub fn open(data: &Data, path: &str) -> Result<Self, String> {
        let name = data.logical_name(path).map_err(|e| e.to_string())?;
        if !name.starts_with("audio/") {
            return Err("Audio source outside audio namespace".into());
        }
        let ext = std::path::Path::new(&name)
            .extension()
            .and_then(|s| s.to_str())
            .ok_or("Missing audio extension")?;
        if !["wav", "flac", "ogg", "mp3"].contains(&ext) {
            return Err("Unsupported audio extension".into());
        }
        let source = data.stream(&name).map_err(|e| format!("{name}: {e}"))?;
        let stream = MediaSourceStream::new(
            Box::new(source),
            MediaSourceStreamOptions {
                buffer_len: 64 * 1024,
            },
        );
        let mut hint = Hint::new();
        hint.with_extension(ext);
        let format = symphonia::default::get_probe()
            .probe(
                &hint,
                stream,
                FormatOptions::default(),
                MetadataOptions::default()
                    .limit_tag_bytes(Limit::Maximum(64 * 1024))
                    .limit_visual_bytes(Limit::Maximum(0)),
            )
            .map_err(|e| format!("Audio probe {name}: {e}"))?;
        let track = format
            .default_track(TrackType::Audio)
            .ok_or("No audio track")?;
        let params = track
            .codec_params
            .as_ref()
            .and_then(|p| p.audio())
            .ok_or("No audio codec parameters")?;
        let rate = params.sample_rate.ok_or("Missing audio sample rate")?;
        let channels = params
            .channels
            .as_ref()
            .ok_or("Missing audio channels")?
            .count();
        if !(8000..=192000).contains(&rate) || !(1..=2).contains(&channels) {
            return Err("Audio must be mono/stereo, 8..192kHz".into());
        }
        if params
            .max_frames_per_packet
            .is_some_and(|n| n > MAX_FRAMES as u64)
        {
            return Err("Audio packet exceeds frame budget".into());
        }
        let decoder = symphonia::default::get_codecs()
            .make_audio_decoder(params, &AudioDecoderOptions::default())
            .map_err(|e| e.to_string())?;
        let duration = track
            .duration
            .and_then(|d| track.time_base.and_then(|tb| tb.calc_duration(d)))
            .map(|t| t.as_secs_f64())
            .or_else(|| track.num_frames.map(|n| n as f64 / rate as f64));
        let (track, time_base) = (track.id, track.time_base);
        Ok(Self {
            format,
            decoder,
            track,
            rate,
            channels,
            duration,
            time_base,
            pcm: Vec::new(),
            cursor: 0,
            seek_target: None,
            // Transform codecs require synthesis/overlap state before target.
            // Vorbis permits8192-sample blocks, including low sample rates.
            preroll: match ext {
                "mp3" => 0.5,
                "ogg" => 0.5f64.max(16384.0 / rate as f64),
                _ => 0.0,
            },
        })
    }
    pub fn sample_rate(&self) -> u32 {
        self.rate
    }
    pub fn duration(&self) -> Option<f64> {
        self.duration.filter(|n| n.is_finite() && *n > 0.0)
    }
    pub fn buffered_samples(&self) -> usize {
        self.pcm.capacity()
    }
    pub fn next_frame(&mut self) -> Result<Option<[f32; 2]>, String> {
        // Bound skips: malformed streams with thousands of empty/foreign packets
        // are errors, not an infinite mixer/UI stall.
        for _ in 0..4096 {
            if self.cursor < self.pcm.len() {
                let left = self.pcm[self.cursor];
                let right = if self.channels == 2 {
                    self.pcm[self.cursor + 1]
                } else {
                    left
                };
                self.cursor += self.channels;
                return if left.is_finite() && right.is_finite() {
                    Ok(Some([left, right]))
                } else {
                    Err("Non-finite decoded audio".into())
                };
            }
            let Some(packet) = self
                .format
                .next_packet()
                .map_err(|e| format!("Audio packet: {e}"))?
            else {
                return Ok(None);
            };
            if packet.track_id != self.track {
                continue;
            }
            if packet.data.len() > 2 * 1024 * 1024 {
                return Err("Encoded audio packet exceeds budget".into());
            }
            let decoded = self
                .decoder
                .decode(&packet)
                .map_err(|e| format!("Audio decode: {e}"))?;
            if decoded.frames() > MAX_FRAMES
                || decoded.spec().rate() != self.rate
                || decoded.spec().channels().count() != self.channels
            {
                return Err("Audio packet size/specification changed".into());
            }
            self.pcm.resize(decoded.samples_interleaved(), 0.0);
            decoded.copy_to_slice_interleaved(&mut self.pcm);
            self.cursor = 0;
            if let Some(target) = self.seek_target {
                // Quantize the requested time ONCE in source samples. Going via
                // nanosecond-rounded packet times can shift half-sample targets
                // by one frame (observed real44.1kHz Vorbis se_07).
                let tb = self.time_base.ok_or("Seek requires audio timebase")?;
                let denom = tb.denom.get() as i128;
                let numerator =
                    packet.pts.get() as i128 * tb.numer.get() as i128 * self.rate as i128;
                let start = (numerator + denom / 2).div_euclid(denom);
                let skip = usize::try_from((target as i128 - start).max(0)).unwrap_or(usize::MAX);
                if skip >= decoded.frames() {
                    self.cursor = self.pcm.len();
                    continue;
                }
                self.cursor = skip * self.channels;
                self.seek_target = None;
            }
        }
        Err("Audio packet progress budget exceeded".into())
    }
    pub fn seek(&mut self, seconds: f64) -> Result<(), String> {
        if !seconds.is_finite() || !(0.0..=86400.0).contains(&seconds) {
            return Err("Invalid audio seek position".into());
        }
        let seconds = self.duration().map_or(seconds, |n| seconds % n);
        let time = Time::try_from_secs_f64((seconds - self.preroll).max(0.0))
            .ok_or("Audio seek time overflow")?;
        self.format
            .seek(
                SeekMode::Accurate,
                SeekTo::Time {
                    time,
                    track_id: Some(self.track),
                },
            )
            .map_err(|e| format!("Audio seek: {e}"))?;
        self.decoder.reset();
        self.cursor = 0;
        self.pcm.clear();
        self.seek_target = Some((seconds * self.rate as f64).round() as u64);
        Ok(())
    }
}
