//! Turns a song into sound, from any second on.

use crate::load::{Broadcast, Held, Source};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::Arc;
use timbre_convert::Sound;

/// Of a live stream, in one go
const PIECES: u32 = if cfg!(test) { 4 } else { 700 };

/// Gives frames of left and right to `push` until the song or `until` ends, or `push` wants no more.
/// A live stream has no seconds to begin or end at: it is played as it comes.
pub fn decode(song: &Held, from: f64, until: Option<f64>, rate: u32, stop: &Arc<AtomicBool>, mut push: impl FnMut([f32; 2]) -> bool) -> Result<(), String> {
    let load = song.load().clone();
    let mut resampler = Resampler::default();
    let Some(size) = load.size(stop)? else {
        // The place of every piece is remembered while the file is open, so it is opened anew about once an hour
        while let Some(first) = load.next_piece(stop).map_err(|e| e.to_string())? {
            let source = Broadcast { load: load.clone(), piece: std::io::Cursor::new(first), left: PIECES, stop: stop.clone() };
            if !play(&mut Sound::from_source(source, "this stream")?, &mut resampler, rate, stop, &mut push)? {
                break;
            }
        }
        return Ok(());
    };
    let whole = load.whole();
    let source = Source { jumps: from > 0.0 || whole, load, position: 0, size, stop: stop.clone() };
    // The first way also looks for where exactly the song begins and ends, which may be written at the end of the file
    let mut sound = if whole { Sound::open(source, "this song") } else { Sound::from_source(source, "this song") }?;
    if let Some(until) = until {
        sound.stop_at(until);
    }
    if from > 0.0 {
        sound.jump(from)?;
    }
    play(&mut sound, &mut resampler, rate, stop, &mut push).map(drop)
}

/// False if nobody wants to hear more
fn play(sound: &mut Sound, resampler: &mut Resampler, rate: u32, stop: &AtomicBool, push: &mut impl FnMut([f32; 2]) -> bool) -> Result<bool, String> {
    let step = f64::from(sound.rate()) / f64::from(rate);
    while let Some(frames) = sound.read()? {
        if stop.load(SeqCst) {
            return Ok(false);
        }
        for frame in frames {
            for frame in resampler.push(*frame, step) {
                if !push(frame) {
                    return Ok(false);
                }
            }
        }
    }
    Ok(true)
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
