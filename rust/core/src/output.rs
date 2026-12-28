//! Hands the sound to the phone. One song sits on the deck, the next one waits beside it, decoded
//! already, so it follows without a gap even while the phone sleeps.

use crate::decode::decode;
use crate::load::{Held, Trouble};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// So much decoded sound waits ahead of what is heard
const AHEAD_SECONDS: usize = 8;

#[derive(Default)]
struct Shared {
    stop: Arc<AtomicBool>,
    done: AtomicBool,
    /// Frames heard
    played: AtomicU64,
    /// Frames of silence in the middle, because nothing was ready
    silent: AtomicU64,
    trouble: Mutex<Option<Trouble>>,
}

/// How much sound the system takes at a time. Two of these wait there, and are still heard after a press
/// of Pause or Next. Left to itself PulseAudio takes two seconds, while a phone takes little anyway.
fn piece(rate: u32) -> cpal::BufferSize {
    if cfg!(target_os = "linux") { cpal::BufferSize::Fixed(rate / 20) } else { cpal::BufferSize::Default }
}

/// A song that is being decoded, from some second on
pub struct Deck {
    /// The entry in the queue
    pub key: u64,
    pub song: Held,
    from: f64,
    rate: u32,
    sound: rtrb::Consumer<f32>,
    shared: Arc<Shared>,
}

impl Deck {
    pub fn new(key: u64, song: Held, from: f64, until: Option<f64>, rate: u32) -> Deck {
        let (mut out, sound) = rtrb::RingBuffer::new(rate as usize * 2 * AHEAD_SECONDS);
        let shared = Arc::new(Shared::default());
        let (mine, held) = (shared.clone(), song.clone());
        std::thread::spawn(move || {
            let push = |frame: [f32; 2]| {
                while out.slots() < 2 {
                    if mine.stop.load(SeqCst) {
                        return false;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
                let _ = (out.push(frame[0]), out.push(frame[1]));
                true
            };
            if let Err(text) = decode(&held, from, until, rate, &mine.stop, push) {
                let trouble = held.load().trouble().unwrap_or(Trouble { text, refused: false });
                *mine.trouble.lock().unwrap() = Some(trouble);
            }
            mine.done.store(true, SeqCst);
        });
        Deck { key, song, from, rate, sound, shared }
    }

    fn is_over(&self) -> bool {
        self.shared.done.load(SeqCst) && self.sound.is_empty()
    }
}

impl Drop for Deck {
    fn drop(&mut self) {
        self.shared.stop.store(true, SeqCst);
    }
}

/// How the song on the deck is doing
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look {
    pub key: u64,
    /// Seconds into the file
    pub at: f64,
    pub heard: bool,
    /// Seconds of sound that are ready
    pub ahead: f64,
    pub over: bool,
    pub trouble: Option<Trouble>,
    pub gaps: f64,
    /// How often a next song has followed by itself
    pub turns: u64,
}

#[derive(Default)]
struct Decks {
    now: Option<Deck>,
    next: Option<Deck>,
    /// Played ones. They are let go outside the sound callback, which must never wait.
    old: Vec<Deck>,
    turns: u64,
}

pub struct Output {
    decks: Mutex<Decks>,
    pub rate: u32,
    paused: AtomicBool,
    closed: AtomicBool,
    broken: AtomicBool,
    volume: AtomicU32,
    /// The output that the user chose, by the number the phone gives it. Empty for the usual one.
    device: Mutex<String>,
}

impl Output {
    pub fn new(rate: u32) -> Arc<Output> {
        Arc::new(Output { decks: Mutex::default(), rate, paused: AtomicBool::new(true), closed: AtomicBool::new(false), broken: AtomicBool::new(false), volume: AtomicU32::new(1f32.to_bits()), device: Mutex::default() })
    }

    /// The rate the phone likes best
    pub fn natural_rate() -> u32 {
        let config = cpal::default_host().default_output_device().and_then(|device| device.default_output_config().ok());
        config.map_or(48000, |config| config.sample_rate())
    }

    /// Number and name of each output there is
    pub fn devices() -> Vec<(String, String)> {
        let Ok(devices) = cpal::default_host().output_devices() else { return Vec::new() };
        devices.filter_map(|device| Some((device.id().ok()?.id().to_string(), device.description().ok()?.name().to_string()))).collect()
    }
    pub fn choose(&self, device: &str) {
        *self.device.lock().unwrap() = device.into();
        self.broken.store(true, SeqCst);
    }

    pub fn put(&self, deck: Deck) {
        let mut decks = self.decks.lock().unwrap();
        let before = [decks.now.replace(deck), decks.next.take()];
        drop(decks);
        drop(before);
    }
    /// The same song from another second: what comes next can stay
    pub fn put_again(&self, deck: Deck) {
        let before = self.decks.lock().unwrap().now.replace(deck);
        drop(before);
    }
    pub fn put_next(&self, deck: Option<Deck>) {
        let before = std::mem::replace(&mut self.decks.lock().unwrap().next, deck);
        drop(before);
    }
    /// Goes to the next song at once. False if there is none.
    pub fn turn(&self) -> bool {
        let mut decks = self.decks.lock().unwrap();
        let Some(next) = decks.next.take() else { return false };
        let before = decks.now.replace(next);
        drop(decks);
        drop(before);
        true
    }
    pub fn clear(&self) {
        let mut decks = self.decks.lock().unwrap();
        let before = (decks.now.take(), decks.next.take());
        drop(decks);
        drop(before);
    }

    pub fn now(&self) -> Option<Look> {
        let mut decks = self.decks.lock().unwrap();
        let old = std::mem::take(&mut decks.old);
        let turns = decks.turns;
        let look = decks.now.as_ref().map(|deck| {
            let played = deck.shared.played.load(SeqCst);
            Look {
                key: deck.key,
                at: deck.from + played as f64 / f64::from(deck.rate),
                heard: played > 0,
                ahead: deck.sound.slots() as f64 / 2.0 / f64::from(deck.rate),
                over: deck.is_over(),
                trouble: deck.shared.trouble.lock().unwrap().clone(),
                gaps: deck.shared.silent.load(SeqCst) as f64 / f64::from(deck.rate),
                turns,
            }
        });
        drop(decks);
        drop(old);
        look
    }
    pub fn song(&self) -> Option<Held> {
        self.decks.lock().unwrap().now.as_ref().map(|deck| deck.song.clone())
    }
    /// Is a live stream on the deck?
    pub fn is_live(&self) -> bool {
        self.song().is_some_and(|song| song.load().is_live())
    }
    /// The same for what waits beside it
    pub fn next_is_live(&self) -> bool {
        self.decks.lock().unwrap().next.as_ref().is_some_and(|deck| deck.song.load().is_live())
    }
    /// The entry that waits, and what is wrong with it
    pub fn next(&self) -> Option<(u64, Option<Trouble>)> {
        self.decks.lock().unwrap().next.as_ref().map(|deck| (deck.key, deck.shared.trouble.lock().unwrap().clone()))
    }

    pub fn pause(&self, paused: bool) {
        self.paused.store(paused, SeqCst);
    }
    /// From 0 to 1
    pub fn volume(&self) -> f32 {
        f32::from_bits(self.volume.load(SeqCst))
    }
    pub fn set_volume(&self, volume: f32) {
        self.volume.store(volume.clamp(0.0, 1.0).to_bits(), SeqCst);
    }

    /// Called by the phone each time it wants sound
    pub fn fill(&self, out: &mut [f32]) {
        out.fill(0.0);
        if self.paused.load(SeqCst) {
            return;
        }
        let volume = f32::from_bits(self.volume.load(SeqCst));
        let mut guard = self.decks.lock().unwrap();
        let decks = &mut *guard;
        let mut done = 0;
        while done < out.len() {
            let Some(deck) = &mut decks.now else { return };
            let count = (out.len() - done).min(deck.sound.slots()) / 2 * 2;
            if let Ok(chunk) = deck.sound.read_chunk(count) {
                for (into, sample) in out[done..].iter_mut().zip(chunk) {
                    *into = sample * volume;
                }
            }
            deck.shared.played.fetch_add(count as u64 / 2, SeqCst);
            done += count;
            if done == out.len() {
                return;
            }
            // Trouble stays on the deck, so the player sees it
            let fine = deck.is_over() && deck.shared.trouble.lock().unwrap().is_none();
            if fine && decks.next.is_some() {
                let next = decks.next.take();
                let before = std::mem::replace(&mut decks.now, next);
                decks.old.extend(before);
                decks.turns += 1;
                continue;
            }
            if !fine && deck.shared.played.load(SeqCst) > 0 {
                deck.shared.silent.fetch_add((out.len() - done) as u64 / 2, SeqCst);
            }
            return;
        }
    }

    /// Opens the phone's sound output, again when it goes away, as when headphones are unplugged, and
    /// not at all while nothing plays.
    /// `tell` is for the user.
    pub fn open(self: &Arc<Self>, tell: impl Fn(String) + Send + 'static) {
        let output = self.clone();
        std::thread::spawn(move || {
            let mut stream = None;
            let mut quiet = Instant::now();
            let (mut failing, mut missing) = (false, String::new());
            while !output.closed.load(SeqCst) {
                let paused = output.paused.load(SeqCst);
                if !paused {
                    quiet = Instant::now();
                }
                if output.broken.swap(false, SeqCst) {
                    stream = None;
                }
                if paused && quiet.elapsed() > Duration::from_secs(5) {
                    stream = None;
                } else if !paused && stream.is_none() {
                    match output.start() {
                        Ok((started, gone)) => {
                            stream = Some(started);
                            failing = false;
                            if !gone.is_empty() && gone != missing {
                                tell("Saved output unavailable. Using the default.".into());
                            }
                            missing = gone;
                        }
                        Err(_) => {
                            if !std::mem::replace(&mut failing, true) {
                                tell("No sound output is available. Timbre keeps trying.".into());
                            }
                            std::thread::sleep(Duration::from_secs(1));
                        }
                    }
                }
                std::thread::sleep(Duration::from_millis(if stream.is_none() && paused { 100 } else { 50 }));
            }
        });
    }

    /// With the chosen output, if that one is gone
    fn start(self: &Arc<Self>) -> Result<(cpal::Stream, String), String> {
        let host = cpal::default_host();
        let chosen = self.device.lock().unwrap().clone();
        let own = if chosen.is_empty() { None } else { host.output_devices().ok().and_then(|mut all| all.find(|device| device.id().is_ok_and(|id| id.id() == chosen))) };
        // Headphones that are gone, for one
        let gone = if own.is_none() { chosen.clone() } else { String::new() };
        let device = own.or_else(|| host.default_output_device()).ok_or("no sound output")?;
        let build = |buffer_size| {
            let config = cpal::StreamConfig { channels: 2, sample_rate: self.rate, buffer_size };
            let (mine, broken) = (self.clone(), self.clone());
            let failed = move |error: cpal::Error| {
                if !matches!(error.kind(), cpal::ErrorKind::Xrun | cpal::ErrorKind::RealtimeDenied) {
                    broken.broken.store(true, SeqCst);
                }
            };
            device.build_output_stream(config, move |out: &mut [f32], _: &cpal::OutputCallbackInfo| mine.fill(out), failed, None)
        };
        let wanted = piece(self.rate);
        let stream = build(wanted).or_else(|why| if wanted == cpal::BufferSize::Default { Err(why) } else { build(cpal::BufferSize::Default) }).map_err(|e| e.to_string())?;
        stream.play().map_err(|e| e.to_string())?;
        Ok((stream, gone))
    }

    pub fn close(&self) {
        self.closed.store(true, SeqCst);
        self.clear();
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    #[test]
    fn only_a_moment_of_sound_waits_outside_timbre() {
        let cpal::BufferSize::Fixed(frames) = super::piece(48000) else { panic!("PulseAudio would take two seconds") };
        // Less than this and a busy computer makes gaps, more and it is noticed
        assert!((1200..=3600).contains(&frames), "{frames}");
    }
}
