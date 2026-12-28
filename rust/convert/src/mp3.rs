//! Writes MP3 with LAME.

use crate::Frame;
use mp3lame_encoder::{Bitrate, Builder, DualPcm, Encoder, FlushGap, Mode, MonoPcm, Quality};
use std::io::{Seek, SeekFrom, Write};

/// Frames that LAME gets at once
const PIECE: usize = 4608;

/// Only these can have 320 kbit/s
pub fn rate_for(rate: u32) -> u32 {
    match rate {
        32000 | 44100 | 48000 => rate,
        _ if rate.is_multiple_of(11025) => 44100,
        _ => 48000,
    }
}

pub struct Mp3<W: Write + Seek> {
    lame: Encoder,
    out: W,
    mono: bool,
    /// Where the sound starts, after the tags
    start: u64,
    sides: [Vec<f32>; 2],
    bytes: Vec<u8>,
}

impl<W: Write + Seek> Mp3<W> {
    /// `rate` is one that `rate_for` gives
    pub fn new(mut out: W, channels: usize, rate: u32, tags: &[(&str, String)]) -> Result<Mp3<W>, String> {
        let mono = channels == 1;
        let failed = |e: mp3lame_encoder::BuildError| e.to_string();
        let mut lame = Builder::new().ok_or("not enough memory")?;
        lame.set_num_channels(channels as u8).map_err(failed)?;
        lame.set_sample_rate(rate).map_err(failed)?;
        lame.set_output_sample_rate(std::num::NonZeroU32::new(rate)).map_err(failed)?;
        lame.set_brate(Bitrate::Kbps320).map_err(failed)?;
        lame.set_mode(if mono { Mode::Mono } else { Mode::JointStereo }).map_err(failed)?;
        // What FFmpeg asks for
        lame.set_quality(Quality::Good).map_err(failed)?;
        let lame = lame.build().map_err(failed)?;
        let tags = id3(tags);
        out.write_all(&tags).map_err(|e| e.to_string())?;
        Ok(Mp3 { lame, out, mono, start: tags.len() as u64, sides: Default::default(), bytes: Vec::new() })
    }

    pub fn push(&mut self, frames: &[Frame]) -> Result<(), String> {
        for frames in frames.chunks(PIECE) {
            for (side, samples) in self.sides.iter_mut().enumerate() {
                samples.clear();
                samples.extend(frames.iter().map(|frame| frame[side]));
            }
            self.bytes.clear();
            // As much as LAME says it can need
            self.bytes.reserve(frames.len() * 5 / 4 + 7200);
            let [left, right] = &self.sides;
            let done = if self.mono { self.lame.encode_to_vec(MonoPcm(left), &mut self.bytes) } else { self.lame.encode_to_vec(DualPcm { left, right }, &mut self.bytes) };
            done.map_err(|e| e.to_string())?;
            self.out.write_all(&self.bytes).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn finish(mut self) -> Result<W, String> {
        self.bytes.clear();
        self.bytes.reserve(7200);
        self.lame.flush_to_vec::<FlushGap>(&mut self.bytes).map_err(|e| e.to_string())?;
        self.out.write_all(&self.bytes).map_err(|e| e.to_string())?;
        // LAME left the first frame empty. It says how long the song is, and what to leave out at both
        // ends, so that players can play it without a gap.
        self.bytes.clear();
        self.bytes.reserve(self.lame.lame_tag_size());
        if self.lame.lame_tag_encode_to_vec(&mut self.bytes).is_some() {
            let write = |out: &mut W, bytes: &[u8], start| {
                out.seek(SeekFrom::Start(start))?;
                out.write_all(bytes)?;
                out.seek(SeekFrom::End(0))
            };
            write(&mut self.out, &self.bytes, self.start).map_err(|e| e.to_string())?;
        }
        Ok(self.out)
    }
}

/// An ID3 tag, version 2.4
fn id3(tags: &[(&str, String)]) -> Vec<u8> {
    // Seven bits in each byte
    let length = |length: usize| [21, 14, 7, 0].map(|shift| (length >> shift) as u8 & 0x7f);
    let mut frames = Vec::new();
    for (name, value) in tags {
        frames.extend(name.as_bytes());
        frames.extend(length(value.len() + 1));
        // No flags, and UTF-8
        frames.extend([0, 0, 3]);
        frames.extend(value.as_bytes());
    }
    if frames.is_empty() {
        return frames;
    }
    let mut tag = b"ID3\x04\0\0".to_vec();
    tag.extend(length(frames.len()));
    tag.extend(frames);
    tag
}
