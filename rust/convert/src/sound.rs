//! Turns a file into sound, from any second on.

use std::collections::VecDeque;
use std::io::{Read, Seek, SeekFrom};
#[cfg(target_os = "android")]
use std::time::Duration;
use symphonia::core::codecs::audio::well_known::CODEC_ID_AAC;
use symphonia::core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia::core::codecs::registry::CodecRegistry;
use symphonia::core::errors::Error;
use symphonia::core::formats::{probe::Hint, FormatReader, SeekMode, SeekTo, TrackType};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::packet::Packet;
use symphonia::core::units::{Time, TimeBase, Timestamp};
use timbre_files::Source;

use crate::surround::Surround;
#[cfg(target_os = "android")]
use crate::system::{Got, System};

/// Left and right
pub type Frame = [f32; 2];

/// Decoders need a little of what comes before to get into it: Opus the most, 80 ms.
const RUN_UP: f64 = 0.25;

pub struct Sound<'s> {
    /// None only while it is being opened again
    format: Option<Box<dyn FormatReader + 's>>,
    decoder: Decoder,
    /// False while the audio is still arriving
    seekable: bool,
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
    /// Read already to find out what kind of sound comes out
    first: VecDeque<Packet>,
    /// Frame at which the next packet should begin, counted from the start of the file
    at: Option<i64>,
    /// Frames before this one are left out
    from: i64,
    to: i64,
    samples: Vec<f32>,
    frames: Vec<Frame>,
}

enum Decoder {
    Usual(Box<dyn AudioDecoder>),
    Surround(Surround),
    #[cfg(target_os = "android")]
    System(System),
}

/// Symphonia knows only the plain kind, in mono and stereo
const OTHER_AAC: &str = "this kind of AAC (HE-AAC or surround) can't be played yet";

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
        let seekable = source.is_seekable();
        Sound::start(MediaSourceStream::new(Box::new(source), Default::default()), seekable, name)
    }

    fn start(stream: MediaSourceStream<'s>, seekable: bool, name: &str) -> Result<Sound<'s>, String> {
        let failed = |why: &dyn std::fmt::Display| format!("Cannot open {name}: {why}");
        let mut hint = Hint::new();
        if let Some((_, ending)) = name.rsplit_once('.') {
            hint.with_extension(&ending.to_lowercase());
        }
        #[allow(unused_mut)]
        let mut format = symphonia::default::get_probe().probe(&hint, stream, Default::default(), Default::default()).map_err(|e| failed(&told(e)))?;
        let track = format.default_track(TrackType::Audio).ok_or_else(|| failed(&"there is no sound in it"))?.clone();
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
        let rate = settings.sample_rate.filter(|rate| *rate > 0).ok_or_else(|| failed(&"its sample rate is not known"))?;
        let base = track.time_base.or(TimeBase::try_from_recip(rate)).ok_or_else(|| failed(&"it has no clock"))?;
        let channels = settings.channels.as_ref().map_or(2, |channels| channels.count());
        #[cfg(target_os = "android")]
        if settings.codec == CODEC_ID_AAC {
            let about = settings.extra_data.as_deref().map(Vec::from).unwrap_or_else(|| about_aac(rate, settings.channels.as_ref().map_or(0, |_| channels)));
            if needs_system(&about, rate, channels) {
                let mut first = VecDeque::new();
                match listen(&mut *format, track.id, base, System::new(&about, rate, channels), &mut first) {
                    Ok(system) => {
                        let (rate, channels) = (system.rate, system.channels);
                        return Ok(Sound {
                            track: track.id, base, channels, decoder: Decoder::System(system), seekable, format: Some(format), name: name.into(), rate, begin, end: i64::MAX,
                            ended: false, before, waiting: None, first, at: None, from: 0, to: i64::MAX, samples: Vec::new(), frames: Vec::new(),
                        });
                    }
                    Err(error) => return Err(failed(&error)),
                }
            }
        }
        let decoder = match settings.extra_data.as_deref().and_then(Surround::new) {
            Some(surround) => Decoder::Surround(surround.map_err(|e| failed(&e))?),
            None => Decoder::Usual(codecs.make_audio_decoder(&settings, &AudioDecoderOptions::default()).map_err(|e| {
                let refused = settings.codec == CODEC_ID_AAC && matches!(e, Error::Unsupported(_));
                failed(&if refused { OTHER_AAC.into() } else { told(e) })
            })?),
        };
        let first = VecDeque::new();
        Ok(Sound {
            track: track.id,
            base,
            channels,
            decoder,
            seekable,
            format: Some(format),
            name: name.into(),
            rate,
            begin,
            end: i64::MAX,
            ended: false,
            before,
            waiting: None,
            first,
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
        let from = self.frame_at(seconds);
        if !self.seekable {
            // What comes later can be waited for
            if self.at.unwrap_or(0).max(self.from) > from {
                return Err("This song is still arriving, so it can't go back yet.".into());
            }
            self.from = from;
            return Ok(());
        }
        self.from = from;
        let start = self.frame_at((seconds - RUN_UP).max(0.0));
        if self.ended || start <= 0 {
            return self.reopen(start);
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
        self.reopen(start)
    }

    /// Opens the file again and reads up to this frame.
    fn reopen(&mut self, frame: i64) -> Result<(), String> {
        let format = self.format.take().ok_or("the sound is not open")?;
        let mut stream = format.into_inner();
        stream.seek(SeekFrom::Start(0)).map_err(|e| format!("Cannot open {}: {e}", self.name))?;
        let again = Sound::start(stream, self.seekable, &self.name)?;
        *self = Sound { from: self.from, to: self.to, begin: self.begin, end: self.end, ..again };
        if frame > 0 {
            self.find(frame, 1)?;
        }
        Ok(())
    }

    fn seek(&mut self, seconds: f64) -> bool {
        self.waiting = None;
        self.first.clear();
        self.at = None;
        match &mut self.decoder {
            Decoder::Usual(decoder) => decoder.reset(),
            Decoder::Surround(surround) => surround.reset(),
            #[cfg(target_os = "android")]
            Decoder::System(system) => system.reset(),
        }
        let Some(time) = Time::try_from_secs_f64(seconds) else { return false };
        let to = SeekTo::Time { time, track_id: Some(self.track) };
        self.format.as_mut().is_some_and(|format| format.seek(SeekMode::Accurate, to).is_ok())
    }

    /// Reads up to the packet that holds this frame. False if the first ones all begin later: then
    /// the last of those comes next.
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
                    self.waiting = Some(packet);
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
        if let Some(packet) = self.first.pop_front() {
            return Ok(Some(packet));
        }
        next_of(self.format.as_deref_mut().ok_or("the sound is not open")?, self.track)
    }

    /// Fills `frames` with the next sound from Android's decoder, and says when it begins. None at the end.
    #[cfg(target_os = "android")]
    fn read_system(&mut self) -> Result<Option<i64>, String> {
        let mut wait = Duration::ZERO;
        loop {
            let Decoder::System(system) = &mut self.decoder else { return Ok(None) };
            match system.take(&mut self.samples, wait)? {
                Got::Sound(begins) => {
                    if system.rate != self.rate {
                        return Err(format!("Cannot play {}: its sound changes halfway", self.name));
                    }
                    self.frames.clear();
                    self.frames.extend(self.samples.chunks_exact(system.channels.max(1)).map(both_sides));
                    return Ok(Some((begins as f64 / 1e6 * self.rate as f64).round() as i64 - self.begin));
                }
                Got::End => return Ok(None),
                Got::Nothing => {}
            }
            let packet = match self.waiting.take() {
                Some(packet) => Some(packet),
                None => self.packet()?,
            };
            let Decoder::System(system) = &mut self.decoder else { return Ok(None) };
            let sent = match &packet {
                Some(packet) => system.send(&packet.data, micros(self.base, packet))?,
                None => system.end()?,
            };
            // Without room, the packet waits until some sound has been taken
            wait = if sent { Duration::ZERO } else { Duration::from_millis(20) };
            if !sent {
                self.waiting = packet;
            }
        }
    }

    /// The next piece of sound, never empty. None at the end.
    pub fn read(&mut self) -> Result<Option<&[Frame]>, String> {
        loop {
            #[cfg(target_os = "android")]
            if matches!(self.decoder, Decoder::System(_)) {
                let Some(begins) = self.read_system()? else { return Ok(None) };
                match self.cut(self.at.unwrap_or(begins)) {
                    Cut::Here(range) => return Ok(Some(&self.frames[range])),
                    Cut::Before => continue,
                    Cut::After => return Ok(None),
                }
            }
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
            self.frames.clear();
            match &mut self.decoder {
                Decoder::Usual(decoder) => match decoder.decode(&packet) {
                    Ok(sound) => {
                        // An HE-AAC file can look like a plain one with half the frames
                        if sound.spec().rate() != self.rate {
                            return Err(format!("Cannot play {}: {OTHER_AAC}", self.name));
                        }
                        let channels = sound.num_planes().max(1);
                        sound.copy_to_vec_interleaved(&mut self.samples);
                        self.frames.extend(self.samples.chunks_exact(channels).map(both_sides));
                    }
                    // One damaged piece doesn't stop the song
                    Err(Error::DecodeError(_)) => {}
                    Err(error) => return Err(told(error)),
                },
                Decoder::Surround(surround) => {
                    let channels = surround.channels();
                    self.frames.extend(surround.decode(&packet.data).chunks_exact(channels).map(both_sides));
                }
                // Done above: it takes packets and gives sound at its own pace
                #[cfg(target_os = "android")]
                Decoder::System(_) => return Ok(None),
            }
            if self.frames.is_empty() {
                // Vorbis gives nothing for its first packet, and a damaged one gives nothing either
                self.at = None;
                continue;
            }
            match self.cut(begins) {
                Cut::Here(range) => return Ok(Some(&self.frames[range])),
                Cut::Before => {}
                Cut::After => return Ok(None),
            }
        }
    }

    /// Which part of `frames` is wanted, if they begin here
    fn cut(&mut self, begins: i64) -> Cut {
        let length = self.frames.len() as i64;
        self.at = Some(begins + length);
        let to = self.to.min(self.end.saturating_sub(self.begin));
        if begins >= to {
            return Cut::After;
        }
        let first = self.from.saturating_sub(begins).clamp(0, length) as usize;
        let last = to.saturating_sub(begins).clamp(0, length) as usize;
        if first < last { Cut::Here(first..last) } else { Cut::Before }
    }
}

enum Cut {
    Here(std::ops::Range<usize>),
    /// All of it comes before what is wanted
    Before,
    After,
}

fn next_of(format: &mut (dyn FormatReader + '_), track: u32) -> Result<Option<Packet>, String> {
    loop {
        match format.next_packet() {
            Ok(Some(packet)) if packet.track_id != track => {}
            Ok(packet) => return Ok(packet),
            // A file that was cut off plays as far as it goes
            Err(Error::IoError(error)) if error.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
            Err(error) => return Err(told(error)),
        }
    }
}

/// When a packet begins, counted from the start of the file
#[cfg(target_os = "android")]
fn micros(base: TimeBase, packet: &Packet) -> i64 {
    base.calc_time(packet.pts).map_or(0, |time| (time.as_secs_f64() * 1e6).round() as i64)
}

/// Feeds the decoder until the first sound comes, which tells its real rate. What was fed is put into
/// `first`, because it has to be decoded once more.
#[cfg(target_os = "android")]
fn listen(format: &mut (dyn FormatReader + '_), track: u32, base: TimeBase, system: Result<System, String>, first: &mut VecDeque<Packet>) -> Result<System, String> {
    let (mut system, mut samples, mut next) = (system?, Vec::new(), None);
    loop {
        match system.take(&mut samples, Duration::from_millis(20))? {
            Got::Sound(_) if system.rate > 0 && system.channels > 0 => {
                system.reset();
                first.extend(next);
                return Ok(system);
            }
            Got::End => return Err("there is no sound in it".into()),
            _ => {}
        }
        if next.is_none() {
            next = next_of(format, track)?;
        }
        match &next {
            Some(packet) => {
                if system.send(&packet.data, micros(base, packet))? {
                    first.extend(next.take());
                }
            }
            None => drop(system.end()?),
        }
    }
}

#[cfg(any(test, target_os = "android"))]
const RATES: [u32; 13] = [96000, 88200, 64000, 48000, 44100, 32000, 24000, 22050, 16000, 12000, 11025, 8000, 7350];

/// What an AAC file without a container leaves out: the plain kind, at this rate, with so many channels
#[cfg(any(test, target_os = "android"))]
fn about_aac(rate: u32, channels: usize) -> Vec<u8> {
    let rate = RATES.iter().position(|known| *known == rate).unwrap_or(4) as u16;
    let channels = if channels == 8 { 7 } else { channels as u16 };
    (2 << 11 | rate << 7 | channels << 3).to_be_bytes().to_vec()
}

/// Whether this is AAC that symphonia can't play, or perhaps not in full. The plain kind at a low rate
/// can hold the high tones in a way that only shows while it is decoded.
#[cfg(any(test, target_os = "android"))]
fn needs_system(about: &[u8], rate: u32, channels: usize) -> bool {
    const PLAIN: u8 = 2;
    let kind = about.first().map_or(0, |first| first >> 3);
    let own = about.get(..2).map(|two| u16::from_be_bytes([two[0], two[1]]) >> 7 & 15).and_then(|place| RATES.get(place as usize)).copied();
    // 0: the channels are described further on, where symphonia doesn't look
    let described = about.get(1).is_some_and(|second| second >> 3 & 15 == 0);
    kind != PLAIN || described || !(1..=2).contains(&channels) || rate.min(own.unwrap_or(rate)) <= 24000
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_unusual_aac_goes_to_the_phone() {
        let plain = about_aac(44100, 2);
        assert_eq!(plain, [0x12, 0x10], "as FFmpeg writes it");
        assert!(!needs_system(&plain, 44100, 2));
        assert!(!needs_system(&about_aac(48000, 1), 48000, 1));
        assert!(needs_system(&about_aac(48000, 6), 48000, 6), "surround");
        assert!(needs_system(&[0x12, 0x00, 0x05, 0x88], 44100, 2), "four channels, each described");
        assert!(needs_system(&about_aac(22050, 2), 22050, 2), "perhaps HE-AAC");
        assert!(needs_system(&about_aac(22050, 2), 44100, 2), "HE-AAC that names the rate it ends up with");
        assert!(needs_system(&[0x2b, 0x92, 0x08, 0x00], 44100, 2), "HE-AAC that says so");
    }
}
