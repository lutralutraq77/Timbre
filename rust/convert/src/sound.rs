//! Turns a file into sound, from any second on.

use std::io::{Read, Seek, SeekFrom};
use symphonia::core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia::core::codecs::registry::CodecRegistry;
use symphonia::core::errors::Error;
use symphonia::core::formats::{probe::Hint, FormatReader, SeekMode, SeekTo, TrackType};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::packet::Packet;
use symphonia::core::units::{Time, TimeBase, Timestamp};
use timbre_files::Source;

/// Left and right
pub type Frame = [f32; 2];

/// Decoders need a little of what comes before to get into it: Opus the most, 80 ms.
const RUN_UP: f64 = 0.25;

pub struct Sound<'s> {
    /// None only while it is being opened again
    format: Option<Box<dyn FormatReader + 's>>,
    decoder: Box<dyn AudioDecoder>,
    name: String,
    track: u32,
    base: TimeBase,
    rate: u32,
    channels: usize,
    /// Where the song begins and ends in the sound, as the packets count it
    begin: i64,
    end: i64,
    /// Symphonia can't jump back any more after some kinds of file have ended
    ended: bool,
    /// What a WebM file with Opus leaves out at the beginning
    before: Option<i64>,
    /// Read already while jumping, and still to be decoded
    waiting: Option<Packet>,
    /// Frame at which the next packet should begin, counted from the start of the file
    at: Option<i64>,
    /// Frames before this one are left out
    from: i64,
    to: i64,
    samples: Vec<f32>,
    frames: Vec<Frame>,
}

fn told(error: Error) -> String {
    match error {
        Error::IoError(error) => error.to_string(),
        error => error.to_string(),
    }
}

impl<'s> Sound<'s> {
    /// `name` is only a hint: what's in the file decides.
    pub fn open(mut file: impl Read + Seek + Send + Sync + 's, name: &str) -> Result<Sound<'s>, String> {
        let edges = timbre_files::edges(&mut file).ok().flatten();
        let mut sound = Sound::from_source(Source::new(file).map_err(|e| format!("Cannot open {name}: {e}"))?, name)?;
        if let Some((begin, end)) = edges {
            sound.begin = sound.frame_at(begin);
            sound.end = sound.frame_at(end);
        }
        Ok(sound)
    }

    /// For audio that is still arriving. Such a source should say that it is not seekable.
    pub fn from_source(source: impl MediaSource + 's, name: &str) -> Result<Sound<'s>, String> {
        Sound::start(MediaSourceStream::new(Box::new(source), Default::default()), name)
    }

    fn start(stream: MediaSourceStream<'s>, name: &str) -> Result<Sound<'s>, String> {
        let failed = |why: &dyn std::fmt::Display| format!("Cannot open {name}: {why}");
        let mut hint = Hint::new();
        if let Some((_, ending)) = name.rsplit_once('.') {
            hint.with_extension(&ending.to_lowercase());
        }
        let format = symphonia::default::get_probe().probe(&hint, stream, Default::default(), Default::default()).map_err(|e| failed(&told(e)))?;
        let track = format.default_track(TrackType::Audio).ok_or_else(|| failed(&"there is no sound in it"))?;
        let settings = track.codec_params.as_ref().and_then(|codec| codec.audio()).ok_or_else(|| failed(&"its kind of sound is not known"))?;
        let mut codecs = CodecRegistry::new();
        symphonia::default::register_enabled_codecs(&mut codecs);
        codecs.register_audio_decoder::<symphonia_adapter_libopus::OpusDecoder>();
        // An Opus file says how much to leave out at its beginning. The decoder would do that wherever
        // it starts, so it isn't told. An Ogg file counts this part of the sound too, WebM doesn't.
        let (mut begin, mut before) = (0, None);
        let mut settings = settings.clone();
        if let Some(head) = settings.extra_data.as_mut().filter(|head| head.starts_with(b"OpusHead") && head.len() >= 12) {
            let left_out = u16::from_le_bytes([head[10], head[11]]) as i64;
            if format.format_info().short_name == "ogg" {
                begin = left_out;
            } else {
                before = Some(left_out);
            }
            head[10..12].fill(0);
        }
        let decoder = codecs.make_audio_decoder(&settings, &AudioDecoderOptions::default()).map_err(|e| failed(&told(e)))?;
        let rate = settings.sample_rate.filter(|rate| *rate > 0).ok_or_else(|| failed(&"its sample rate is not known"))?;
        Ok(Sound {
            track: track.id,
            base: track.time_base.or(TimeBase::try_from_recip(rate)).ok_or_else(|| failed(&"it has no clock"))?,
            channels: settings.channels.as_ref().map_or(2, |channels| channels.count()),
            decoder,
            format: Some(format),
            name: name.into(),
            rate,
            begin,
            end: i64::MAX,
            ended: false,
            before,
            waiting: None,
            at: None,
            from: 0,
            to: i64::MAX,
            samples: Vec::new(),
            frames: Vec::new(),
        })
    }

    /// Frames per second
    pub fn rate(&self) -> u32 {
        self.rate
    }

    /// In the file. What comes out is always left and right.
    pub fn channels(&self) -> usize {
        self.channels
    }

    fn frame_at(&self, seconds: f64) -> i64 {
        (seconds * self.rate as f64).round() as i64
    }

    fn begins(&self, packet: &Packet) -> i64 {
        let begins = self.base.calc_time(packet.pts).map_or(0, |time| self.frame_at(time.as_secs_f64())) - self.begin;
        match self.before {
            // WebM counts in milliseconds, and what is left out is taken off rounded down, so this is
            // half to one and a half milliseconds late. Opus packets last a multiple of 2.5 ms.
            Some(before) => (begins + before - 48 + 60).div_euclid(120) * 120 - before,
            None => begins,
        }
    }

    /// Stops at this second of the file, such as where a chapter ends
    pub fn stop_at(&mut self, seconds: f64) {
        self.to = self.frame_at(seconds);
    }

    /// Goes on at exactly this second of the file. After the end, there is no sound.
    pub fn jump(&mut self, seconds: f64) -> Result<(), String> {
        let seconds = seconds.max(0.0);
        self.from = self.frame_at(seconds);
        let start = self.frame_at((seconds - RUN_UP).max(0.0));
        if self.ended || start <= 0 {
            return self.from_the_beginning(start);
        }
        let begin = self.begin as f64 / self.rate as f64;
        // Symphonia can land too late in a WebM file, so look, and ask for an earlier place
        for earlier in [0.0, 5.0, 15.0, 60.0] {
            let place = begin + seconds - RUN_UP - earlier;
            if place <= 0.0 {
                break;
            }
            if self.seek(place) && self.find(start, 32)? {
                return Ok(());
            }
        }
        self.from_the_beginning(start)
    }

    /// Opens the file again and reads up to this frame.
    fn from_the_beginning(&mut self, frame: i64) -> Result<(), String> {
        let format = self.format.take().ok_or("the sound is not open")?;
        let mut stream = format.into_inner();
        stream.seek(SeekFrom::Start(0)).map_err(|e| format!("Cannot open {}: {e}", self.name))?;
        let again = Sound::start(stream, &self.name)?;
        *self = Sound { from: self.from, to: self.to, begin: self.begin, end: self.end, ..again };
        if frame > 0 {
            self.find(frame, usize::MAX)?;
        }
        Ok(())
    }

    fn seek(&mut self, seconds: f64) -> bool {
        self.waiting = None;
        self.at = None;
        self.decoder.reset();
        let Some(time) = Time::try_from_secs_f64(seconds) else { return false };
        let to = SeekTo::Time { time, track_id: Some(self.track) };
        self.format.as_mut().is_some_and(|format| format.seek(SeekMode::Accurate, to).is_ok())
    }

    /// Reads up to the packet that holds this frame. False if the first ones all begin later.
    fn find(&mut self, frame: i64, most_later: usize) -> Result<bool, String> {
        let (mut later, mut found) = (0, false);
        while let Some(packet) = self.packet()? {
            let begins = self.begins(&packet);
            let length = self.base.calc_time(Timestamp::new(packet.dur.get() as i64)).map_or(0, |time| self.frame_at(time.as_secs_f64()));
            if begins <= frame {
                found = true;
                if begins + length > frame {
                    self.waiting = Some(packet);
                    return Ok(true);
                }
            } else if found {
                self.waiting = Some(packet);
                return Ok(true);
            } else {
                later += 1;
                if later >= most_later {
                    return Ok(false);
                }
            }
        }
        Ok(found)
    }

    fn packet(&mut self) -> Result<Option<Packet>, String> {
        let packet = self.next_packet();
        self.ended |= !matches!(packet, Ok(Some(_)));
        packet
    }

    fn next_packet(&mut self) -> Result<Option<Packet>, String> {
        let format = self.format.as_mut().ok_or("the sound is not open")?;
        loop {
            match format.next_packet() {
                Ok(Some(packet)) if packet.track_id != self.track => {}
                Ok(packet) => return Ok(packet),
                // A file that was cut off plays as far as it goes
                Err(Error::IoError(error)) if error.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
                Err(error) => return Err(told(error)),
            }
        }
    }

    /// The next piece of sound, never empty. None at the end.
    pub fn next(&mut self) -> Result<Option<&[Frame]>, String> {
        loop {
            let packet = match self.waiting.take() {
                Some(packet) => packet,
                None => match self.packet()? {
                    Some(packet) => packet,
                    None => return Ok(None),
                },
            };
            let begins = match self.at {
                Some(at) => at,
                // The decoder leaves out what the encoder put before the song
                None => self.begins(&packet) + packet.trim_start.get() as i64,
            };
            let sound = match self.decoder.decode(&packet) {
                Ok(sound) => sound,
                // One damaged piece doesn't stop the song
                Err(Error::DecodeError(_)) => {
                    self.at = None;
                    continue;
                }
                Err(error) => return Err(told(error)),
            };
            let channels = sound.num_planes().max(1);
            sound.copy_to_vec_interleaved(&mut self.samples);
            self.frames.clear();
            self.frames.extend(self.samples.chunks_exact(channels).map(both_sides));
            if self.frames.is_empty() {
                // Vorbis gives nothing for its first packet
                self.at = None;
                continue;
            }
            self.at = Some(begins + self.frames.len() as i64);
            let to = self.to.min(self.end.saturating_sub(self.begin));
            if begins >= to {
                return Ok(None);
            }
            let first = self.from.saturating_sub(begins).clamp(0, self.frames.len() as i64) as usize;
            let last = to.saturating_sub(begins).clamp(0, self.frames.len() as i64) as usize;
            if first < last {
                return Ok(Some(&self.frames[first..last]));
            }
        }
    }
}

/// Mixes any number of channels, in the usual order, into two.
fn both_sides(all: &[f32]) -> Frame {
    const LESS: f32 = std::f32::consts::FRAC_1_SQRT_2;
    let (centre, behind) = match all {
        [one] => return [*one; 2],
        [left, right] => return [*left, *right],
        [_, _, centre] => (*centre, &all[3..]),
        [_, _, behind @ ..] if all.len() == 4 => (0.0, behind),
        [_, _, centre, behind @ ..] if all.len() == 5 => (*centre, behind),
        // The deepest tones have a channel of their own, which is left out
        [_, _, centre, _, behind @ ..] => (*centre, behind),
        [] => return [0.0; 2],
    };
    let side = |side: usize| all[side] + LESS * (centre + behind.iter().skip(side).step_by(2).sum::<f32>());
    let loudest = 1.0 + LESS * (1.0 + behind.len().div_ceil(2) as f32);
    [side(0) / loudest, side(1) / loudest]
}
