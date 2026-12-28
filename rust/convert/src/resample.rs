//! Changes how many frames per second a sound has, without shifting it in time.

use crate::Frame;
use std::f64::consts::PI;

/// Zero crossings of the filter on each side
const REACH: f64 = 64.0;
/// Filters are kept for this many places between two frames, and mixed for what lies between those
const PLACES: usize = 512;
/// Keeps everything up to 20 kHz of a CD, and leaves nothing above its highest tone
const HIGHEST: f64 = 21.0 / 22.05;
/// Shape of the window around the filter: about 90 dB quieter outside
const WINDOW: f64 = 9.0;

pub struct Resampler {
    from: u64,
    to: u64,
    /// Frames of the filter on each side
    half: usize,
    /// One filter of `2 * half` numbers for each place, and one more for the next frame
    filters: Vec<f32>,
    /// What is still needed. The first of them is this many frames from the start, plus `half`.
    waiting: Vec<Frame>,
    gone: u64,
    taken: u64,
    given: u64,
}

impl Resampler {
    pub fn new(from: u32, to: u32) -> Resampler {
        let down = (to as f64 / from as f64).min(1.0);
        let half = (REACH / down).ceil() as usize;
        let highest = down * HIGHEST;
        let mut filters = Vec::with_capacity((PLACES + 1) * 2 * half);
        for place in 0..=if from == to { 0 } else { PLACES } {
            let filter: Vec<f64> = (0..2 * half)
                .map(|tap| {
                    let away = tap as f64 + 1.0 - half as f64 - place as f64 / PLACES as f64;
                    let x = PI * highest * away;
                    let edge = (1.0 - (away / half as f64).powi(2)).max(0.0);
                    if x == 0.0 { bessel(WINDOW) } else { x.sin() / x * bessel(WINDOW * edge.sqrt()) }
                })
                .collect();
            let sum: f64 = filter.iter().sum();
            filters.extend(filter.iter().map(|part| (part / sum) as f32));
        }
        Resampler { from: from as u64, to: to as u64, half, filters, waiting: vec![[0.0; 2]; half], gone: 0, taken: 0, given: 0 }
    }

    pub fn push(&mut self, frames: &[Frame], out: &mut Vec<Frame>) {
        self.taken += frames.len() as u64;
        if self.from == self.to {
            out.extend_from_slice(frames);
            return;
        }
        self.waiting.extend_from_slice(frames);
        self.give(u64::MAX, out);
    }

    /// Gives what is left. In all there are as many frames as last as long as what came in.
    pub fn finish(&mut self, out: &mut Vec<Frame>) {
        if self.from != self.to {
            self.waiting.extend(std::iter::repeat_n([0.0; 2], self.half + 1));
            self.give((self.taken * self.to).div_ceil(self.from), out);
        }
    }

    fn give(&mut self, end: u64, out: &mut Vec<Frame>) {
        let taps = 2 * self.half;
        while self.given < end {
            let place = self.given * self.from;
            // The filter starts `half - 1` frames before this one, and `half` were put before the start
            let start = (place / self.to + 1 - self.gone) as usize;
            let Some(frames) = self.waiting.get(start..start + taps) else { break };
            let between = (place % self.to) as f64 / self.to as f64 * PLACES as f64;
            let (row, mix) = (between as usize, between.fract() as f32);
            let (one, next) = self.filters[row * taps..(row + 2) * taps].split_at(taps);
            let mut sum = [0.0; 2];
            for ((frame, one), next) in frames.iter().zip(one).zip(next) {
                let part = one + (next - one) * mix;
                sum[0] += frame[0] * part;
                sum[1] += frame[1] * part;
            }
            out.push(sum);
            self.given += 1;
        }
        let done = ((self.given * self.from / self.to + 1).saturating_sub(self.gone) as usize).min(self.waiting.len());
        self.waiting.drain(..done);
        self.gone += done as u64;
    }
}

/// The modified Bessel function of the first kind, which makes a Kaiser window
fn bessel(x: f64) -> f64 {
    let (mut sum, mut part, mut n) = (1.0, 1.0, 1.0);
    while part > sum * 1e-12 {
        part *= (x / 2.0 / n).powi(2);
        sum += part;
        n += 1.0;
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(rate: u32, pitch: f64, frames: usize) -> Vec<Frame> {
        let at = |n: usize, shift: f64| (0.5 * (2.0 * PI * pitch * n as f64 / rate as f64 + shift).sin()) as f32;
        (0..frames).map(|n| [at(n, 0.0), at(n, 1.0)]).collect()
    }

    fn resample(from: u32, to: u32, frames: &[Frame], piece: usize) -> Vec<Frame> {
        let (mut resampler, mut out) = (Resampler::new(from, to), Vec::new());
        frames.chunks(piece).for_each(|frames| resampler.push(frames, &mut out));
        resampler.finish(&mut out);
        out
    }

    /// The loudest difference from what it should be, in dB, away from both ends
    fn wrong(out: &[Frame], right: &[Frame]) -> f64 {
        let middle = 400..out.len().min(right.len()) - 400;
        let most = middle.flat_map(|n| [0, 1].map(|side| (out[n][side] - right[n][side]).abs())).fold(0.0, f32::max);
        20.0 * (most as f64).max(1e-9).log10()
    }

    #[test]
    fn tones_stay_the_same_tones() {
        for (from, to) in [(44100, 48000), (48000, 44100), (22050, 48000), (96000, 48000), (88200, 44100), (11025, 48000), (44056, 48000)] {
            for pitch in [100.0, 1000.0, 5000.0, 10000.0, 16000.0, 19500.0] {
                if pitch < from as f64 * 0.44 {
                    let out = resample(from, to, &tone(from, pitch, from as usize / 5), 1000);
                    let error = wrong(&out, &tone(to, pitch, out.len()));
                    assert!(error < -80.0, "{pitch} Hz from {from} to {to}: {error} dB");
                }
            }
        }
    }

    #[test]
    fn tones_that_no_longer_fit_disappear() {
        let out = resample(96000, 48000, &tone(96000, 30000.0, 20000), 1000);
        let error = wrong(&out, &vec![[0.0; 2]; out.len()]);
        assert!(error < -80.0, "{error} dB");
    }

    #[test]
    fn lasts_as_long_and_the_pieces_do_not_matter() {
        for (from, to, frames, expected) in [(44100, 48000, 44100, 48000), (44100, 48000, 1, 2), (48000, 44100, 4801, 4411), (96000, 48000, 7, 4), (44100, 44100, 9, 9), (44100, 48000, 0, 0)] {
            let sound = tone(from, 440.0, frames);
            let whole = resample(from, to, &sound, usize::MAX);
            assert_eq!(whole.len(), expected, "{frames} from {from} to {to}");
            assert!(whole == resample(from, to, &sound, 13));
        }
    }
}
