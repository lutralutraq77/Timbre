//! Turns a song into sound, from any second on.

use crate::load::{Held, Source};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::Arc;
use symphonia::core::codecs::{audio::AudioDecoderOptions, registry::CodecRegistry};
use symphonia::core::errors::Error;
use symphonia::core::formats::{probe::Hint, SeekMode, SeekTo, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::units::Time;

/// Gives frames of left and right to `push` until the song or `until` ends, or `push` wants no more.
pub fn decode(song: &Held, from: f64, until: Option<f64>, rate: u32, stop: &Arc<AtomicBool>, mut push: impl FnMut([f32; 2]) -> bool) -> Result<(), String> {
    let load = song.load().clone();
    let size = load.size(stop)?;
    let source = Source { jumps: from > 0.0 || load.whole(), load, position: 0, size, stop: stop.clone() };
    let stream = MediaSourceStream::new(Box::new(source), Default::default());
    let mut format = symphonia::default::get_probe().probe(&Hint::new(), stream, Default::default(), Default::default()).map_err(|e| e.to_string())?;
    let mut codecs = CodecRegistry::new();
    symphonia::default::register_enabled_codecs(&mut codecs);
    codecs.register_audio_decoder::<symphonia_adapter_libopus::OpusDecoder>();
    let track = format.default_track(TrackType::Audio).ok_or("there is no sound in the file")?;
    let (id, base) = (track.id, track.time_base);
    let settings = track.codec_params.as_ref().and_then(|c| c.audio()).ok_or("unknown kind of sound")?;
    let mut decoder = codecs.make_audio_decoder(settings, &AudioDecoderOptions::default()).map_err(|e| e.to_string())?;
    let seconds = |pts| base.and_then(|base| base.calc_time(pts)).map(|time| time.as_secs_f64());
    if from > 0.0 {
        // In WebM a jump can land seconds too late. Then aim earlier, and throw away what comes before.
        for early in [0.5, 6.0, 15.0, f64::MAX] {
            let time = Time::try_from_secs_f64((from - early).max(0.0)).ok_or("no such time")?;
            let landed = format.seek(SeekMode::Accurate, SeekTo::Time { time, track_id: Some(id) }).map_err(|e| e.to_string())?;
            if early >= from || seconds(landed.actual_ts).is_none_or(|at| at <= from) {
                break;
            }
        }
        decoder.reset();
    }
    let mut samples: Vec<f32> = Vec::new();
    let mut resampler = Resampler::default();
    while let Some(packet) = format.next_packet().map_err(|e| e.to_string())? {
        if stop.load(SeqCst) {
            return Ok(());
        }
        if packet.track_id != id {
            continue;
        }
        let sound = match decoder.decode(&packet) {
            Ok(sound) => sound,
            Err(Error::DecodeError(_)) => continue,
            Err(error) => return Err(error.to_string()),
        };
        let (channels, own) = (sound.num_planes().max(1), f64::from(sound.spec().rate()));
        sound.copy_to_vec_interleaved(&mut samples);
        let start = seconds(packet.pts);
        // Without times in the file, everything counts from the start
        let skip = start.map_or(0, |start| ((from - start) * own).round().max(0.0) as usize);
        let keep = until.zip(start).map_or(usize::MAX, |(until, start)| ((until - start) * own).round().max(0.0) as usize);
        for frame in samples.chunks_exact(channels).take(keep).skip(if from > 0.0 { skip } else { 0 }) {
            for frame in resampler.push([frame[0], frame[1.min(channels - 1)]], own / f64::from(rate)) {
                if !push(frame) {
                    return Ok(());
                }
            }
        }
        if keep < samples.len() / channels {
            return Ok(());
        }
    }
    Ok(())
}

/// A smooth curve through four samples. Songs at the phone's own rate, as nearly all from YouTube, pass unchanged.
#[derive(Default)]
struct Resampler {
    last: [[f32; 2]; 3],
    /// Where the next frame out lies, counted in frames in, from `last[1]` on
    at: f64,
    filled: usize,
}

impl Resampler {
    fn push(&mut self, frame: [f32; 2], step: f64) -> impl Iterator<Item = [f32; 2]> {
        let same = step == 1.0;
        let [a, b, c] = self.last;
        self.last = [b, c, frame];
        self.filled += 1;
        let mut at = self.at;
        let count = if same { 1 } else if self.filled < 3 { 0 } else if at < 1.0 { ((1.0 - at) / step).ceil() as usize } else { 0 };
        if !same && self.filled >= 3 {
            self.at = at + count as f64 * step - 1.0;
        }
        (0..count).map(move |_| {
            if same {
                return frame;
            }
            let t = at as f32;
            at += step;
            std::array::from_fn(|side| {
                let (a, b, c, d) = (a[side], b[side], c[side], frame[side]);
                b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)))
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resampling_keeps_the_length_and_the_tone() {
        for (from, to) in [(48000, 48000), (44100, 48000), (48000, 44100), (22050, 48000)] {
            let mut resampler = Resampler::default();
            let tone = |n: usize, rate: i32| (n as f64 / f64::from(rate) * 440.0 * std::f64::consts::TAU).sin() as f32;
            let out: Vec<_> = (0..from as usize).flat_map(|n| resampler.push([tone(n, from); 2], f64::from(from) / f64::from(to))).collect();
            assert!((out.len() as i32 - to).abs() <= 5, "{from} to {to}: {}", out.len());
            let off = out.iter().enumerate().map(|(n, frame)| {
                let right = (n as f64 / f64::from(to) * 440.0 * std::f64::consts::TAU).sin() as f32;
                (frame[0] - right).abs()
            });
            let worst = off.fold(0.0, f32::max);
            assert!(worst < 0.01, "{from} to {to}: off by {worst}");
        }
    }
}
