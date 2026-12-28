//! Android's own AAC decoder, for the kinds that symphonia doesn't know. It takes packets and gives
//! sound in its own time, so each piece of sound says when it begins.

use ndk::media::media_codec::{DequeuedInputBufferResult, DequeuedOutputBufferInfoResult, MediaCodec, MediaCodecDirection};
use ndk::media::media_format::MediaFormat;
use std::time::{Duration, Instant};

/// Marks the end, going in and coming out (`AMEDIACODEC_BUFFER_FLAG_END_OF_STREAM`)
const LAST: u32 = 4;
/// Longer than any phone needs for one packet
const PATIENCE: Duration = Duration::from_secs(10);

pub struct System {
    codec: MediaCodec,
    /// Known with the first sound
    pub rate: u32,
    pub channels: usize,
    floats: bool,
    ending: bool,
    over: bool,
}

// SAFETY: Android's codecs may be used from any thread
unsafe impl Send for System {}
// SAFETY: a shared reference is never used for anything but reading the numbers above
unsafe impl Sync for System {}

pub enum Got {
    /// It wants more packets first
    Nothing,
    /// Sound, and when it begins, in microseconds
    Sound(i64),
    End,
}

fn failed(error: impl std::fmt::Display) -> String {
    format!("this phone can't decode it ({error})")
}

impl System {
    /// `about` is the AudioSpecificConfig of the file
    pub fn new(about: &[u8], rate: u32, channels: usize) -> Result<System, String> {
        let codec = MediaCodec::from_decoder_type("audio/mp4a-latm").ok_or_else(|| failed("no AAC decoder"))?;
        let mut format = MediaFormat::new();
        format.set_str("mime", "audio/mp4a-latm");
        format.set_i32("sample-rate", rate as i32);
        format.set_i32("channel-count", channels as i32);
        format.set_buffer("csd-0", about);
        codec.configure(&format, None, MediaCodecDirection::Decoder).map_err(failed)?;
        codec.start().map_err(failed)?;
        Ok(System { codec, rate: 0, channels: 0, floats: false, ending: false, over: false })
    }

    /// False if it has no room yet: take some sound first.
    pub fn send(&mut self, packet: &[u8], begins: i64) -> Result<bool, String> {
        self.queue(packet, begins, 0)
    }

    /// Nothing comes after this. The rest of the sound can still be taken.
    pub fn end(&mut self) -> Result<bool, String> {
        if !self.ending {
            self.ending = self.queue(&[], 0, LAST)?;
        }
        Ok(self.ending)
    }

    fn queue(&mut self, packet: &[u8], begins: i64, flags: u32) -> Result<bool, String> {
        let DequeuedInputBufferResult::Buffer(mut room) = self.codec.dequeue_input_buffer(Duration::ZERO).map_err(failed)? else { return Ok(false) };
        let into = room.buffer_mut();
        if into.len() < packet.len() {
            return Err(failed("a packet is too long"));
        }
        for (into, byte) in into.iter_mut().zip(packet) {
            into.write(*byte);
        }
        self.codec.queue_input_buffer(room, 0, packet.len(), begins.max(0) as u64, flags).map_err(failed)?;
        Ok(true)
    }

    /// Puts the next sound into `samples`, and waits for it for a moment at most
    pub fn take(&mut self, samples: &mut Vec<f32>, wait: Duration) -> Result<Got, String> {
        samples.clear();
        let until = Instant::now() + if self.ending { PATIENCE } else { wait };
        while !self.over {
            match self.codec.dequeue_output_buffer(until.saturating_duration_since(Instant::now())).map_err(failed)? {
                DequeuedOutputBufferInfoResult::Buffer(piece) => {
                    let (begins, last) = (piece.info().presentation_time_us(), piece.info().flags() & LAST != 0);
                    // The room around the sound holds old bytes
                    let start = piece.info().offset().max(0) as usize;
                    let sound = piece.buffer().get(start..start + piece.info().size().max(0) as usize).unwrap_or_default();
                    if self.floats {
                        samples.extend(sound.chunks_exact(4).map(|bytes| f32::from_ne_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])));
                    } else {
                        samples.extend(sound.chunks_exact(2).map(|bytes| f32::from(i16::from_ne_bytes([bytes[0], bytes[1]])) / 32768.0));
                    }
                    self.codec.release_output_buffer(piece, false).map_err(failed)?;
                    self.over = last;
                    if !samples.is_empty() {
                        return Ok(Got::Sound(begins));
                    }
                }
                DequeuedOutputBufferInfoResult::TryAgainLater if self.ending => return Err(failed("it doesn't answer")),
                DequeuedOutputBufferInfoResult::TryAgainLater => return Ok(Got::Nothing),
                DequeuedOutputBufferInfoResult::OutputFormatChanged => self.look_at(&self.codec.output_format()),
                DequeuedOutputBufferInfoResult::OutputBuffersChanged => {}
            }
        }
        Ok(Got::End)
    }

    fn look_at(&mut self, format: &MediaFormat) {
        const FLOATS: i32 = 4;
        self.rate = format.i32("sample-rate").map_or(self.rate, |rate| rate as u32);
        self.channels = format.i32("channel-count").map_or(self.channels, |channels| channels as usize);
        self.floats = format.i32("pcm-encoding") == Some(FLOATS);
    }

    pub fn reset(&mut self) {
        let _ = self.codec.flush();
        (self.ending, self.over) = (false, false);
    }
}
