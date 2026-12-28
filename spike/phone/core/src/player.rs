//! Loads, decodes and plays songs one after the other as one unbroken stream of sound.

use crate::{App, Song};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::io::{Read, Seek, SeekFrom};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::codecs::registry::CodecRegistry;
use symphonia::core::errors::Error as SoundError;
use symphonia::core::formats::{probe::Hint, TrackType};
use symphonia::core::io::{MediaSource, MediaSourceStream};

/// So much decoded sound waits ahead of what is heard
const AHEAD_SECONDS: usize = 8;

#[derive(Default)]
struct Loaded {
    bytes: Vec<u8>,
    size: Option<u64>,
    error: Option<String>,
    how: String,
}

/// A song that is still being fetched
#[derive(Default)]
struct Load {
    state: Mutex<Loaded>,
    more: Condvar,
    dropped: AtomicBool,
}

impl Load {
    fn start(app: &Arc<App>, song: &Song) -> Arc<Load> {
        let load = Arc::new(Load::default());
        let (mine, app, song) = (load.clone(), app.clone(), song.clone());
        app.runtime.handle().clone().spawn(async move {
            if let Err(error) = mine.fetch(&app, &song).await {
                mine.state.lock().unwrap().error = Some(error);
            }
            mine.more.notify_all();
        });
        load
    }

    async fn fetch(&self, app: &App, song: &Song) -> Result<(), String> {
        let started = Instant::now();
        if song.id.starts_with('/') {
            let bytes = std::fs::read(&song.id).map_err(|e| e.to_string())?;
            let mut state = self.state.lock().unwrap();
            (state.size, state.bytes, state.how) = (Some(bytes.len() as u64), bytes, "file".into());
            return Ok(());
        }
        let mut stream = app.engine.stream(&song.id).await.map_err(|e| e.to_string())?;
        let mut at = 0;
        while at < stream.size && !self.dropped.load(SeqCst) {
            let piece = app.engine.read(&mut stream, at).await.map_err(|e| e.to_string())?;
            at += piece.len() as u64;
            let mut state = self.state.lock().unwrap();
            if state.size.is_none() {
                state.how = format!("{:?} itag {}, first bytes after {} ms", stream.route, stream.itag, started.elapsed().as_millis());
            }
            state.size = Some(stream.size);
            state.bytes.extend(piece);
            drop(state);
            self.more.notify_all();
        }
        Ok(())
    }

    /// Waits until there is something at `position`, the song has ended or loading failed.
    fn wait(&self, position: u64) -> std::sync::MutexGuard<'_, Loaded> {
        let state = self.state.lock().unwrap();
        self.more
            .wait_while(state, |s| {
                s.error.is_none() && !self.dropped.load(SeqCst) && s.size.is_none_or(|size| position < size) && position >= s.bytes.len() as u64
            })
            .unwrap()
    }
}

struct Source {
    load: Arc<Load>,
    position: u64,
    size: u64,
}

impl Read for Source {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        let state = self.load.wait(self.position);
        let rest = state.bytes.get(self.position as usize..).unwrap_or(&[]);
        if rest.is_empty() && self.position < self.size {
            return Err(std::io::Error::other(state.error.clone().unwrap_or("stopped".into())));
        }
        let count = rest.len().min(into.len());
        into[..count].copy_from_slice(&rest[..count]);
        self.position += count as u64;
        Ok(count)
    }
}

impl Seek for Source {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        self.position = match to {
            SeekFrom::Start(at) => at,
            SeekFrom::Current(by) => self.position.saturating_add_signed(by),
            SeekFrom::End(by) => self.size.saturating_add_signed(by),
        };
        Ok(self.position)
    }
}

impl MediaSource for Source {
    // Reading straight on is enough here, and keeps the reader from waiting for the end of the file
    fn is_seekable(&self) -> bool {
        false
    }
    fn byte_len(&self) -> Option<u64> {
        Some(self.size)
    }
}

/// What the sound output reads and counts
struct Shared {
    sound: Mutex<rtrb::Consumer<f32>>,
    paused: AtomicBool,
    stopped: AtomicBool,
    skip: AtomicBool,
    /// Frames handed to the phone, without the silence below
    played: AtomicU64,
    /// Frames to throw away before going on, after Next
    discard: AtomicU64,
    /// Frames of silence because nothing was ready
    silent: AtomicU64,
    /// Whether anything has been heard since the start or a skip: waiting for a first song is no gap
    begun: AtomicBool,
    broken: AtomicBool,
    /// Nothing more will come: silence is no gap any more
    finished: AtomicBool,
    songs: Mutex<Vec<Place>>,
}

/// Where a song lies in the stream of sound
#[derive(Clone, Copy, Default)]
struct Place {
    /// Frame at which it starts
    start: u64,
    index: usize,
    /// Frames of it that nobody heard, because of Next
    thrown: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum End {
    /// The reader says that the file is over
    #[default]
    File,
    Next,
    Stopped,
}

/// What decoding a song met, to tell a whole song from one that was cut short
#[derive(Debug, Default)]
struct Report {
    end: End,
    /// The kind of sound, as the file describes it
    kind: String,
    packets: u64,
    failed: u64,
    first_failure: String,
    /// How the first packet begins
    first_packet: String,
}

fn hex(bytes: &[u8], count: usize) -> String {
    bytes.iter().take(count).map(|b| format!("{b:02x}")).collect()
}

pub struct Player {
    shared: Arc<Shared>,
    songs: Vec<Song>,
    rate: u32,
}

impl Player {
    pub fn start(app: Arc<App>, songs: Vec<Song>) -> Result<Player, String> {
        let config = cpal::default_host()
            .default_output_device()
            .ok_or("no sound output")?
            .default_output_config()
            .map_err(|e| e.to_string())?;
        let rate = config.sample_rate();
        app.log.add(format!("TEST 2: {} songs, sound output {} Hz, {} channels", songs.len(), rate, config.channels()));
        let (producer, consumer) = rtrb::RingBuffer::new(rate as usize * 2 * AHEAD_SECONDS);
        let shared = Arc::new(Shared {
            sound: Mutex::new(consumer),
            paused: AtomicBool::new(false),
            stopped: AtomicBool::new(false),
            skip: AtomicBool::new(false),
            played: AtomicU64::new(0),
            discard: AtomicU64::new(0),
            silent: AtomicU64::new(0),
            begun: AtomicBool::new(false),
            broken: AtomicBool::new(false),
            finished: AtomicBool::new(false),
            songs: Mutex::default(),
        });
        {
            let (app, shared) = (app.clone(), shared.clone());
            std::thread::spawn(move || keep_output(&app, &shared, rate));
        }
        {
            let (app, shared, songs) = (app.clone(), shared.clone(), songs.clone());
            std::thread::spawn(move || note_heard(&app, &shared, &songs, rate));
        }
        {
            let (app, shared, songs) = (app.clone(), shared.clone(), songs.clone());
            std::thread::spawn(move || decode_all(&app, &shared, &songs, producer, rate));
        }
        Ok(Player { shared, songs, rate })
    }

    pub fn pause(&self, paused: bool) {
        self.shared.paused.store(paused, SeqCst);
    }

    pub fn next(&self) {
        self.shared.skip.store(true, SeqCst);
    }

    pub fn stop(&self) {
        self.shared.stopped.store(true, SeqCst);
    }

    /// Number of the song that is heard, its name, seconds into it, whether it is paused, seconds of gaps
    pub fn status(&self) -> (usize, String, u64, bool, f64) {
        let played = self.shared.played.load(SeqCst);
        let songs = self.shared.songs.lock().unwrap();
        let Place { start, index, .. } = songs.iter().rev().find(|place| place.start <= played).copied().unwrap_or_default();
        let name = self.songs.get(index).map_or(String::new(), |song| song.name.clone());
        let gaps = self.shared.silent.load(SeqCst) as f64 / self.rate as f64;
        (index, name, (played - start) / self.rate as u64, self.shared.paused.load(SeqCst), gaps)
    }
}

fn open_output(shared: &Arc<Shared>, rate: u32) -> Result<cpal::Stream, String> {
    let device = cpal::default_host().default_output_device().ok_or("no sound output")?;
    let config = cpal::StreamConfig { channels: 2, sample_rate: rate, buffer_size: cpal::BufferSize::Default };
    let (mine, broken) = (shared.clone(), shared.clone());
    let stream = device
        .build_output_stream(
            config,
            move |out: &mut [f32], _: &cpal::OutputCallbackInfo| fill(&mine, out),
            move |error| {
                if !matches!(error.kind(), cpal::ErrorKind::Xrun | cpal::ErrorKind::RealtimeDenied) {
                    broken.broken.store(true, SeqCst);
                }
            },
            None,
        )
        .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    Ok(stream)
}

/// Called by the phone each time it wants sound
fn fill(shared: &Shared, out: &mut [f32]) {
    out.fill(0.0);
    if shared.paused.load(SeqCst) || shared.stopped.load(SeqCst) {
        return;
    }
    let mut sound = shared.sound.lock().unwrap();
    let discard = shared.discard.load(SeqCst) as usize * 2;
    if discard > 0 {
        let count = discard.min(sound.slots());
        if let Ok(chunk) = sound.read_chunk(count) {
            chunk.commit_all();
        }
        shared.discard.fetch_sub(count as u64 / 2, SeqCst);
        shared.played.fetch_add(count as u64 / 2, SeqCst);
        shared.begun.store(false, SeqCst);
        if count < discard {
            return;
        }
    }
    let count = out.len().min(sound.slots()) / 2 * 2;
    for sample in &mut out[..count] {
        *sample = sound.pop().unwrap_or(0.0);
    }
    shared.played.fetch_add(count as u64 / 2, SeqCst);
    if count > 0 {
        shared.begun.store(true, SeqCst);
    }
    if shared.begun.load(SeqCst) && !shared.finished.load(SeqCst) {
        shared.silent.fetch_add((out.len() - count) as u64 / 2, SeqCst);
    }
}

/// Opens the sound output, and again when it goes away, as when headphones are unplugged.
fn keep_output(app: &App, shared: &Arc<Shared>, rate: u32) {
    while !shared.stopped.load(SeqCst) {
        match open_output(shared, rate) {
            Ok(_stream) => {
                while !shared.stopped.load(SeqCst) && !shared.broken.swap(false, SeqCst) {
                    std::thread::sleep(Duration::from_millis(50));
                }
                if !shared.stopped.load(SeqCst) {
                    app.log.add("the sound output changed, opening it again");
                }
            }
            Err(error) => {
                app.log.add(format!("SOUND OUTPUT FAILED: {error}"));
                std::thread::sleep(Duration::from_secs(1));
            }
        }
    }
}

/// Writes down how long each song was really heard, once the next one begins or everything stops.
fn note_heard(app: &App, shared: &Shared, songs: &[Song], rate: u32) {
    let mut seen = 0;
    loop {
        let stopped = shared.stopped.load(SeqCst);
        let played = shared.played.load(SeqCst);
        let places = shared.songs.lock().unwrap().clone();
        let left = |place: &Place, end: u64| {
            let heard = end.saturating_sub(place.start + place.thrown) as f64 / rate as f64;
            let song = &songs[place.index];
            app.log.add(format!("{}. was heard for {heard:.1} of {} s: {}", place.index + 1, song.seconds, song.name));
        };
        while let Some(next) = places.get(seen + 1).filter(|next| next.start <= played) {
            left(&places[seen], next.start);
            seen += 1;
        }
        if stopped {
            if let Some(place) = places.get(seen) {
                left(place, played);
            }
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn decode_all(app: &Arc<App>, shared: &Shared, songs: &[Song], mut out: rtrb::Producer<f32>, rate: u32) {
    let mut written = 0;
    let mut next: Option<Arc<Load>> = None;
    for (index, song) in songs.iter().enumerate() {
        let load = next.take().unwrap_or_else(|| Load::start(app, song));
        next = songs.get(index + 1).map(|song| Load::start(app, song));
        shared.songs.lock().unwrap().push(Place { start: written, index, thrown: 0 });
        let (begin, mut report) = (written, Report::default());
        let result = decode(shared, &load, &mut out, rate, &mut written, &mut report);
        load.dropped.store(true, SeqCst);
        let seconds = (written - begin) as f64 / rate as f64;
        let how = load.state.lock().unwrap().how.clone();
        let number = index + 1;
        app.log.add(match (&result, report.end) {
            (Err(error), _) => format!("{number}. BROKE OFF after decoding {seconds:.1} of {} s: {error}", song.seconds),
            (_, End::Next) => format!("{number}. left by Next after decoding {seconds:.1} s"),
            (_, End::Stopped) => format!("{number}. stopped after decoding {seconds:.1} s"),
            (_, End::File) if seconds + 3.0 < song.seconds as f64 => format!("{number}. CUT SHORT: the file gave {seconds:.1} of {} s", song.seconds),
            _ => format!("{number}. decoded whole, {seconds:.1} s"),
        });
        app.log.add(format!("{number}. {} ({how}; {}; {} packets, {} not decoded {}; first {})", song.name, report.kind, report.packets, report.failed, report.first_failure, report.first_packet));
        if result.is_err() || report.failed > 0 || (report.end == End::File && seconds + 3.0 < song.seconds as f64) {
            let state = load.state.lock().unwrap();
            app.log.add(format!("{number}. {} of {:?} bytes had come, the file begins {}", state.bytes.len(), state.size, hex(&state.bytes, 400)));
        }
        if shared.stopped.load(SeqCst) {
            if let Some(next) = next {
                next.dropped.store(true, SeqCst);
            }
            app.log.add("TEST 2: stopped");
            return;
        }
        if shared.skip.swap(false, SeqCst) {
            let played = shared.played.load(SeqCst);
            if let Some(place) = shared.songs.lock().unwrap().last_mut() {
                place.thrown = written - played.max(place.start);
            }
            shared.discard.store(written - played, SeqCst);
        }
    }
    shared.finished.store(true, SeqCst);
    app.log.add("TEST 2: the whole list is decoded");
}

fn decode(shared: &Shared, load: &Arc<Load>, out: &mut rtrb::Producer<f32>, rate: u32, written: &mut u64, report: &mut Report) -> Result<(), String> {
    let size = {
        let state = load.wait(0);
        state.size.ok_or_else(|| state.error.clone().unwrap_or("nothing came".into()))?
    };
    let source = Source { load: load.clone(), position: 0, size };
    let stream = MediaSourceStream::new(Box::new(source), Default::default());
    let mut format = symphonia::default::get_probe()
        .probe(&Hint::new(), stream, Default::default(), Default::default())
        .map_err(|e| e.to_string())?;
    let mut codecs = CodecRegistry::new();
    symphonia::default::register_enabled_codecs(&mut codecs);
    codecs.register_audio_decoder::<symphonia_adapter_libopus::OpusDecoder>();
    let track = format.default_track(TrackType::Audio).ok_or("no sound in the file")?;
    let id = track.id;
    report.kind = format!("{}, {:?} long", format.format_info().short_name, track.duration);
    let settings = track.codec_params.as_ref().and_then(|c| c.audio()).ok_or("unknown kind of sound")?;
    report.kind += &format!(", {:?} Hz, {:?} channels, set-up {}", settings.sample_rate, settings.channels.as_ref().map(|c| c.count()), hex(settings.extra_data.as_deref().unwrap_or_default(), 24));
    let mut decoder = codecs.make_audio_decoder(settings, &AudioDecoderOptions::default()).map_err(|e| e.to_string())?;
    let mut samples: Vec<f32> = Vec::new();
    let mut resampler = Resampler::default();
    while let Some(packet) = format.next_packet().map_err(|e| e.to_string())? {
        if packet.track_id != id {
            continue;
        }
        if report.packets == 0 {
            report.first_packet = hex(&packet.data, 12);
        }
        report.packets += 1;
        let sound = match decoder.decode(&packet) {
            Ok(sound) => sound,
            Err(SoundError::DecodeError(error)) => {
                report.failed += 1;
                if report.failed == 1 {
                    report.first_failure = format!("({error}, packet {})", report.packets);
                }
                continue;
            }
            Err(error) => return Err(error.to_string()),
        };
        let (channels, from) = (sound.num_planes().max(1), sound.spec().rate());
        sound.copy_to_vec_interleaved(&mut samples);
        for frame in samples.chunks_exact(channels) {
            let frame = [frame[0], frame[1.min(channels - 1)]];
            for [left, right] in resampler.push(frame, from as f64 / rate as f64) {
                while out.slots() < 2 {
                    if let Some(end) = asked_to_end(shared) {
                        report.end = end;
                        return Ok(());
                    }
                    std::thread::sleep(Duration::from_millis(20));
                }
                let _ = (out.push(left), out.push(right));
                *written += 1;
            }
        }
        if let Some(end) = asked_to_end(shared) {
            report.end = end;
            return Ok(());
        }
    }
    Ok(())
}

fn asked_to_end(shared: &Shared) -> Option<End> {
    if shared.stopped.load(SeqCst) {
        Some(End::Stopped)
    } else {
        shared.skip.load(SeqCst).then_some(End::Next)
    }
}

/// Straight lines between samples: good enough to hear whether it plays, not for the real app.
#[derive(Default)]
struct Resampler {
    last: [f32; 2],
    /// Where the next frame out lies, counted in frames in, from `last` on
    at: f64,
}

impl Resampler {
    fn push(&mut self, frame: [f32; 2], step: f64) -> impl Iterator<Item = [f32; 2]> {
        let (last, mut at) = (std::mem::replace(&mut self.last, frame), self.at);
        let count = if at < 1.0 { ((1.0 - at) / step).ceil() as usize } else { 0 };
        self.at = at + count as f64 * step - 1.0;
        (0..count).map(move |_| {
            let part = at as f32;
            at += step;
            [last[0] + (frame[0] - last[0]) * part, last[1] + (frame[1] - last[1]) * part]
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resampling_keeps_the_length_and_the_shape() {
        for (from, to) in [(48000, 48000), (44100, 48000), (48000, 44100), (22050, 48000)] {
            let mut resampler = Resampler::default();
            let out: Vec<_> = (0..from).flat_map(|n| resampler.push([n as f32 / from as f32; 2], from as f64 / to as f64)).collect();
            assert!((out.len() as i64 - to as i64).abs() <= 1, "{from} to {to}: {}", out.len());
            assert!(out.windows(2).all(|w| w[1][0] >= w[0][0]), "{from} to {to} goes back");
        }
    }

    /// Needs files: PHONE_TEST_FILES="/a.webm /b.m4a" cargo test -- --nocapture
    #[test]
    fn decodes_files_whole() {
        let Ok(files) = std::env::var("PHONE_TEST_FILES") else { return };
        let app = crate::app();
        for file in files.split(' ') {
            let shared = Shared {
                sound: Mutex::new(rtrb::RingBuffer::new(2).1),
                paused: Default::default(), stopped: Default::default(), skip: Default::default(), played: Default::default(),
                discard: Default::default(), silent: Default::default(), begun: Default::default(), broken: Default::default(), finished: Default::default(), songs: Default::default(),
            };
            let (mut out, _keep) = rtrb::RingBuffer::new(48000 * 2 * 200);
            let mut written = 0;
            let load = Load::start(&app, &Song { id: file.into(), name: String::new(), seconds: 0 });
            decode(&shared, &load, &mut out, 48000, &mut written, &mut Report::default()).unwrap();
            println!("{file}: {:.3} s", written as f64 / 48000.0);
        }
    }

    /// A file that comes in pieces, a while after each other, as from YouTube
    #[test]
    fn decodes_a_song_that_is_still_coming() {
        let Ok(file) = std::env::var("PHONE_TEST_SLOW") else { return };
        let bytes = std::fs::read(&file).unwrap();
        let load = Arc::new(Load::default());
        let feed = load.clone();
        std::thread::spawn(move || {
            for piece in bytes.chunks(512 * 1024) {
                std::thread::sleep(Duration::from_millis(300));
                let mut state = feed.state.lock().unwrap();
                state.size = Some(bytes.len() as u64);
                state.bytes.extend(piece);
                drop(state);
                feed.more.notify_all();
            }
        });
        let shared = Shared {
            sound: Mutex::new(rtrb::RingBuffer::new(2).1),
            paused: Default::default(), stopped: Default::default(), skip: Default::default(), played: Default::default(),
            discard: Default::default(), silent: Default::default(), begun: Default::default(), broken: Default::default(), finished: Default::default(), songs: Default::default(),
        };
        let (mut out, _keep) = rtrb::RingBuffer::new(48000 * 2 * 300);
        let mut written = 0;
        let mut report = Report::default();
        let result = decode(&shared, &load, &mut out, 48000, &mut written, &mut report);
        println!("{result:?} {report:?} {:.3} s", written as f64 / 48000.0);
    }
}
