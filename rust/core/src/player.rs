//! Follows the queue: what plays, what comes next, and what to do when a song won't play.
//! It runs apart from the screens, so music goes on while the phone sleeps. The rules follow today's
//! `src/player.js`.

use crate::load::{Held, Load, Trouble};
use crate::output::{Deck, Look, Output};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::ops::Deref;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use timbre_library::{Playing, Queue, Repeat, Song};

/// After a longer pause than this, a live stream goes on with what is on the air by then
const LIVE_PAUSE: Duration = Duration::from_secs(30);

/// A song in the queue. The same song can be in it twice, so each entry has a number of its own.
#[derive(Clone, Debug)]
pub struct Entry {
    key: u64,
    song: Arc<Song>,
}

impl Deref for Entry {
    type Target = Song;
    fn deref(&self) -> &Song {
        &self.song
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Sleep {
    #[default]
    Off,
    /// Seconds left, and the minutes that were chosen
    In { left: f64, minutes: u32 },
    /// At the end of this song or chapter
    AtEnd,
}

/// What the player needs from the rest of the app
pub trait Around: Send + Sync + 'static {
    /// Starts to fetch a song
    fn load(&self, song: &Song) -> Result<Arc<Load>, Trouble>;
    /// Looks for similar songs, and calls `Player::found_similar` when it knows
    fn look_for_similar(&self, song: Arc<Song>, number: u64);
    /// A song counts as played after half a minute
    fn count(&self, song: &Song);
    /// Seconds into an audiobook chapter's file. `None` once it's finished.
    fn keep_position(&self, song: &Song, position: Option<f64>);
}

#[derive(Default)]
struct Session {
    queue: Queue<Entry>,
    keys: u64,
    /// Goes up with every change of the queue that the screens should see
    version: u64,
    /// The user wants to hear something
    intent: bool,
    /// Decided already, so shuffling doesn't change its mind: the entry that comes next, or none
    planned: Option<Option<usize>>,
    /// Goes up when another song begins
    turn: u64,
    /// How many of those began by themselves, as far as the player has noticed
    turns: u64,
    /// Whether this song came by itself: only then may a broken one be skipped
    came: bool,
    skips: u32,
    tries: u32,
    again_at: Option<Instant>,
    next_again: Option<Instant>,
    counted: bool,
    paused_at: Option<Instant>,
    /// The song played to its end, and nothing came after it
    ended: bool,
    /// Similar songs are on their way
    looking: bool,
    /// Goes up with every such look, and with a new queue: a late answer to an older one doesn't count
    lookup: u64,
    looked: HashSet<String>,
    look_again: Option<Instant>,
    /// How often that failed while nothing was left to play
    look_tries: u32,
    waiting: bool,
    sleep: Sleep,
    slept: Option<Instant>,
    positions: BTreeMap<String, f64>,
    position_kept: Option<Instant>,
    messages: Vec<String>,
}

/// What the screens and the lock screen show
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub version: u64,
    pub playing: bool,
    pub loading: bool,
    pub elapsed: f64,
    pub duration: f64,
    pub sleep: Sleep,
    pub at: usize,
    /// To tell the user, each of them once
    pub messages: Vec<String>,
    #[serde(skip)]
    pub song: Option<Arc<Song>>,
}

pub struct Player {
    around: Box<dyn Around>,
    out: Arc<Output>,
    session: Mutex<Session>,
    changed: Condvar,
}

fn start_of(song: &Song) -> f64 {
    song.start_time.max(0.0)
}
fn end_of(song: &Song) -> Option<f64> {
    (song.end_time > start_of(song)).then_some(song.end_time)
}

/// Too close to the end to go on from there, in seconds into the file
fn last_moment(song: &Song) -> f64 {
    let end = end_of(song).unwrap_or(if song.duration > 0.0 { start_of(song) + song.duration } else { f64::MAX });
    end - 0.5
}

impl Player {
    pub fn new(around: Box<dyn Around>, out: Arc<Output>) -> Arc<Player> {
        Arc::new(Player { around, out, session: Mutex::default(), changed: Condvar::new() })
    }

    /// Keeps everything going, on a thread of its own
    pub fn run(self: &Arc<Self>) {
        let player = self.clone();
        std::thread::spawn(move || loop {
            player.tick();
            let session = player.session();
            let wait = Duration::from_millis(if session.intent { 100 } else { 1000 });
            drop(player.changed.wait_timeout(session, wait));
        });
    }

    fn session(&self) -> MutexGuard<'_, Session> {
        self.session.lock().unwrap_or_else(|broken| broken.into_inner())
    }

    /// Does something with the queue, then lets the player look at once
    fn change(&self, work: impl FnOnce(&mut Session)) {
        let mut s = self.session();
        work(&mut s);
        s.version += 1;
        drop(s);
        self.changed.notify_all();
    }

    fn entry(s: &mut Session, song: Song) -> Entry {
        s.keys += 1;
        Entry { key: s.keys, song: Arc::new(song) }
    }

    // What was saved

    pub fn restore(&self, songs: Vec<Song>, at: usize, choices: &Playing, positions: BTreeMap<String, f64>) {
        self.out.set_volume(choices.volume as f32);
        self.change(|s| {
            s.queue = Queue::new(songs.into_iter().map(|song| Self::entry(s, song)).collect());
            s.queue.go_to(at);
            (s.queue.shuffle, s.queue.repeat, s.queue.autoplay) = (choices.shuffle, choices.repeat, choices.autoplay);
            s.positions = positions;
            // Nothing of the queue before may be left
            self.turned(s, false);
            Self::forget_lookups(s);
            (s.intent, s.paused_at) = (false, None);
        });
    }

    /// The queue, and the number of the song in it that plays
    pub fn queue(&self) -> (u64, Vec<Arc<Song>>, usize) {
        let s = self.session();
        (s.version, s.queue.songs.iter().map(|e| e.song.clone()).collect(), s.queue.at)
    }
    pub fn choices(&self) -> (bool, Repeat, bool) {
        let s = self.session();
        (s.queue.shuffle, s.queue.repeat, s.queue.autoplay)
    }

    // What the buttons do

    pub fn play(&self, songs: Vec<Song>, at: usize) {
        self.change(|s| {
            let entries: Vec<Entry> = songs.into_iter().map(|song| Self::entry(s, song)).collect();
            s.queue.play(entries, at);
            Self::forget_lookups(s);
            self.begin(s, None, false);
        });
    }

    pub fn play_at(&self, index: usize) {
        self.change(|s| {
            if index < s.queue.songs.len() {
                s.queue.go_to(index);
                self.begin(s, None, false);
            }
        });
    }

    pub fn pause(&self, paused: bool) {
        self.change(|s| {
            if paused || s.queue.current().is_none() {
                if s.intent {
                    s.paused_at = Some(Instant::now());
                }
                s.intent = false;
                self.out.pause(true);
                return;
            }
            let look = self.out.now();
            let late = self.out.is_live() && s.paused_at.is_none_or(|at| at.elapsed() > LIVE_PAUSE);
            if s.ended && (self.after(s).is_some() || s.queue.runs_out()) {
                // Paused at its end by the sleep timer: go on with the next one
                self.advance(s, false);
            } else if s.ended && look.as_ref().is_none_or(|look| look.over) {
                // Nothing follows, so it begins again
                self.begin(s, None, false);
            } else if look.as_ref().is_none_or(|look| look.trouble.is_some()) {
                self.begin(s, None, false);
            } else if late {
                self.begin(s, look.map(|look| look.at), false);
            } else {
                (s.intent, s.ended) = (true, false);
                self.out.pause(false);
            }
        });
    }

    pub fn toggle(&self) {
        let playing = self.session().intent;
        self.pause(playing);
    }

    pub fn next(&self) {
        self.change(|s| self.advance(s, false));
    }

    pub fn previous(&self) {
        let back = self.glance().elapsed > 3.0 && !self.out.is_live();
        self.change(|s| {
            if back {
                self.jump(s, 0.0);
            } else if s.queue.at > 0 {
                let before = s.queue.at - 1;
                s.queue.go_to(before);
                self.begin(s, None, false);
            }
        });
    }

    /// Seconds into the song or chapter
    pub fn seek(&self, seconds: f64) {
        self.change(|s| self.jump(s, seconds));
    }

    pub fn play_next(&self, song: Song) {
        self.change(|s| {
            let entry = Self::entry(s, song);
            s.queue.play_next(entry);
            self.plan_again(s);
        });
    }
    pub fn enqueue(&self, song: Song) {
        self.change(|s| {
            let entry = Self::entry(s, song);
            s.queue.add(entry);
            self.plan_again(s);
        });
    }
    pub fn remove(&self, index: usize) {
        self.change(|s| {
            s.queue.remove(index);
            self.plan_again(s);
        });
    }
    /// What is known about songs changed. The music goes on.
    pub fn renew(&self, songs: &[Song]) {
        self.change(|s| {
            for entry in &mut s.queue.songs {
                if let Some(new) = songs.iter().find(|new| new.id == entry.song.id) {
                    entry.song = Arc::new(new.clone());
                }
            }
        });
    }
    /// Takes a song that no longer exists out of the queue
    pub fn forget(&self, id: &str) {
        self.change(|s| {
            if s.queue.forget(id) {
                s.intent = false;
                self.out.pause(true);
                self.out.clear();
            }
            self.plan_again(s);
        });
    }
    pub fn choose(&self, shuffle: Option<bool>, repeat: Option<Repeat>, autoplay: Option<bool>) {
        self.change(|s| {
            s.queue.shuffle = shuffle.unwrap_or(s.queue.shuffle);
            s.queue.repeat = repeat.unwrap_or(s.queue.repeat);
            s.queue.autoplay = autoplay.unwrap_or(s.queue.autoplay);
            self.plan_again(s);
        });
    }
    pub fn volume(&self) -> f64 {
        self.out.volume().into()
    }
    pub fn set_volume(&self, volume: f64) {
        self.out.set_volume(volume as f32);
    }
    pub fn sleep(&self, sleep: Sleep) {
        self.change(|s| {
            s.sleep = sleep;
            s.slept = None;
            self.plan_again(s);
        });
    }

    /// The answer to `look_for_similar`, with its number
    pub fn found_similar(&self, number: u64, songs: Result<Vec<Song>, String>) {
        self.change(|s| {
            if s.lookup != number {
                return;
            }
            s.looking = false;
            match songs {
                Ok(songs) => {
                    let entries = songs.into_iter().map(|song| Self::entry(s, song)).collect();
                    s.queue.add_similar(entries);
                    s.look_again = None;
                    s.look_tries = 0;
                }
                Err(error) => {
                    if let Some(id) = s.queue.current().map(|song| song.id.clone()) {
                        s.looked.remove(&id);
                    }
                    s.look_again = Some(Instant::now() + Duration::from_secs(if s.waiting { 2 } else { 10 }));
                    s.look_tries += s.waiting as u32;
                    if s.look_tries >= 3 {
                        self.nothing_follows(s, format!("Autoplay: {error}"));
                    }
                }
            }
            self.plan_again(s);
        });
    }

    fn forget_lookups(s: &mut Session) {
        s.lookup += 1;
        s.looked.clear();
        (s.looking, s.look_again, s.look_tries) = (false, None, 0);
    }

    // How it goes on

    /// The queue changed, so what waits beside the deck may be the wrong song
    fn plan_again(&self, s: &mut Session) {
        s.planned = None;
        let waiting = self.out.next().map(|next| next.0);
        let wanted = self.plan(s).map(|index| s.queue.songs[index].key);
        if waiting.is_some() && waiting != wanted {
            self.out.put_next(None);
        }
        s.next_again = None;
        if wanted.is_some() {
            s.waiting = false;
            if s.ended && s.intent {
                self.advance(s, true);
            }
        }
    }

    /// The song that follows by itself
    fn plan(&self, s: &mut Session) -> Option<usize> {
        if s.sleep == Sleep::AtEnd {
            return None;
        }
        if s.queue.repeat == Repeat::One {
            return (!s.queue.songs.is_empty()).then_some(s.queue.at);
        }
        self.after(s)
    }

    /// The song after this one in the queue
    fn after(&self, s: &mut Session) -> Option<usize> {
        if s.planned.is_none() {
            s.planned = Some(s.queue.following(random));
        }
        s.planned.flatten()
    }

    /// Goes to the next song: the user pressed Next, or this one is over
    fn advance(&self, s: &mut Session, came: bool) {
        let next = if came { self.plan(s) } else { self.after(s) };
        match next {
            Some(index) => {
                let key = s.queue.songs[index].key;
                let ready = self.out.next().is_some_and(|(waiting, trouble)| waiting == key && trouble.is_none());
                s.queue.go_to(index);
                if ready && self.out.turn() {
                    self.turned(s, came);
                    s.intent = true;
                    self.out.pause(false);
                } else {
                    self.begin(s, None, came);
                }
            }
            None if s.queue.runs_out() && s.sleep != Sleep::AtEnd => {
                (s.waiting, s.ended, s.intent) = (true, true, true);
                self.out.clear();
            }
            None => {
                (s.intent, s.ended) = (false, true);
                self.out.pause(true);
            }
        }
    }

    /// Another song is on the deck
    fn turned(&self, s: &mut Session, came: bool) {
        s.turn += 1;
        s.version += 1;
        (s.came, s.counted, s.ended, s.waiting) = (came, false, false, false);
        (s.tries, s.again_at, s.next_again, s.planned) = (0, None, None, None);
        s.position_kept = None;
        if !came {
            s.skips = 0;
        }
    }

    /// Puts the current song on the deck. `from` is a second in its file.
    fn begin(&self, s: &mut Session, from: Option<f64>, came: bool) {
        let Some(entry) = s.queue.current().cloned() else { return };
        let retry = from.is_some();
        if !retry {
            self.turned(s, came);
        }
        s.intent = true;
        self.out.pause(false);
        let from = from.filter(|at| *at < last_moment(&entry)).map_or_else(|| self.resume_at(s, &entry), |at| at.max(start_of(&entry)));
        match self.around.load(&entry) {
            Ok(load) => self.out.put(self.deck(&entry, Held::new(load), from)),
            Err(trouble) => {
                self.out.clear();
                self.failed(s, trouble);
            }
        }
    }

    /// Where a song begins: a chapter goes on where it stopped, unless it was heard to its end
    fn resume_at(&self, s: &Session, entry: &Entry) -> f64 {
        let kept = s.positions.get(&entry.id).copied().filter(|at| entry.book && *at < last_moment(entry));
        kept.unwrap_or(0.0).max(start_of(entry))
    }

    fn deck(&self, entry: &Entry, song: Held, from: f64) -> Deck {
        Deck::new(entry.key, song, from, end_of(entry), self.out.rate)
    }

    /// To another second of the song that is on the deck
    fn jump(&self, s: &mut Session, seconds: f64) {
        let Some(entry) = s.queue.current().cloned() else { return };
        if self.out.is_live() {
            return;
        }
        let from = start_of(&entry) + seconds.max(0.0);
        (s.ended, s.waiting) = (false, false);
        match self.out.song().filter(|song| song.load().trouble().is_none()) {
            Some(song) => self.out.put_again(self.deck(&entry, song, from)),
            None => {
                let intent = s.intent;
                self.begin(s, Some(from), false);
                s.intent = intent;
                self.out.pause(!intent);
            }
        }
        self.keep(s, &entry, from);
    }

    fn keep(&self, s: &mut Session, entry: &Entry, position: f64) {
        if entry.book {
            s.positions.insert(entry.id.clone(), position);
            self.around.keep_position(entry, Some(position));
        }
    }

    /// Tries again after a lost connection. A song that came by itself is skipped if that doesn't help;
    /// one the user chose stops with an explanation, and so does a run of failures.
    fn failed(&self, s: &mut Session, trouble: Trouble) {
        let Some(entry) = s.queue.current().cloned() else { return };
        if !trouble.refused && s.tries < 2 {
            s.tries += 1;
            s.again_at = Some(Instant::now() + Duration::from_secs(1));
            return;
        }
        let next = if s.came && s.skips < 3 && !entry.book && s.queue.repeat != Repeat::One { self.plan(s) } else { None };
        if next.is_some() {
            s.skips += 1;
            let skips = s.skips;
            s.messages.push(format!("Skipped {}. {}", entry.title, sentence(&trouble.text)));
            self.advance(s, true);
            s.skips = skips;
        } else {
            s.intent = false;
            self.out.pause(true);
            let advice = if trouble.refused { "Choose another song." } else { "Tap Reload song in Now Playing, or choose another song." };
            s.messages.push(format!("{} could not play. {} {advice}", entry.title, sentence(&trouble.text)));
        }
        s.version += 1;
    }

    /// Looks at how the song is doing and does what is due. Often enough is ten times a second.
    pub fn tick(&self) {
        let mut guard = self.session();
        let s = &mut *guard;
        let now = Instant::now();
        let before = s.slept.replace(now).unwrap_or(now);
        if !s.intent {
            return;
        }
        let Some(entry) = s.queue.current().cloned() else { return };
        if s.waiting {
            return self.look_for_similar(s, &entry);
        }
        let Some(look) = self.out.now() else {
            if s.again_at.is_some_and(|at| at <= now) {
                s.again_at = None;
                let from = start_of(&entry);
                self.begin(s, Some(from), false);
            }
            return;
        };
        if look.turns != s.turns {
            // The next song began by itself
            s.turns = look.turns;
            if entry.book {
                s.positions.remove(&entry.id);
                self.around.keep_position(&entry, None);
            }
            if let Some(index) = s.queue.songs.iter().position(|e| e.key == look.key) {
                s.queue.go_to(index);
            }
            self.turned(s, true);
            return;
        }
        if look.ahead > 0.0 && look.heard {
            if s.tries > 0 && look.at > 5.0 {
                s.tries = 0;
            }
            s.skips = 0;
            self.time_passes(s, &entry, &look, now - before);
            if !s.intent {
                return;
            }
        }
        if let (Some(trouble), true) = (&look.trouble, look.ahead == 0.0) {
            match s.again_at {
                None => self.failed(s, trouble.clone()),
                Some(at) if at <= now => {
                    s.again_at = None;
                    self.begin(s, Some(look.at), false);
                }
                _ => {}
            }
            return;
        }
        if look.over {
            if entry.book {
                s.positions.remove(&entry.id);
                self.around.keep_position(&entry, None);
            }
            if s.sleep == Sleep::AtEnd {
                s.sleep = Sleep::Off;
                (s.intent, s.ended) = (false, true);
                self.out.pause(true);
            } else {
                self.advance(s, true);
            }
            s.version += 1;
            return;
        }
        if look.heard {
            self.prepare_next(s, now);
            self.look_for_similar(s, &entry);
        }
    }

    fn time_passes(&self, s: &mut Session, entry: &Entry, look: &Look, passed: Duration) {
        let elapsed = look.at - start_of(entry);
        let half = Some(self.length(entry)).filter(|d| *d > 0.0).unwrap_or(60.0) / 2.0;
        if !s.counted && elapsed >= half.min(30.0) {
            s.counted = true;
            self.around.count(entry);
        }
        if s.position_kept.is_none_or(|at| at.elapsed() > Duration::from_secs(1)) {
            s.position_kept = Some(Instant::now());
            self.keep(s, entry, look.at);
        }
        if let Sleep::In { left, .. } = &mut s.sleep {
            *left -= passed.as_secs_f64();
            if *left <= 0.0 {
                s.sleep = Sleep::Off;
                s.intent = false;
                self.out.pause(true);
                s.messages.push("Sleep timer — paused".into());
            }
        }
    }

    /// Decodes the start of the next song ahead of time, once this one is all here
    fn prepare_next(&self, s: &mut Session, now: Instant) {
        let settled = self.out.song().is_some_and(|song| song.load().whole() || song.age() > Duration::from_secs(20));
        if !settled || s.next_again.is_some_and(|at| at > now) {
            return;
        }
        match self.out.next() {
            // What waits of a live stream is soon out of date, so that begins when its turn comes
            Some(_) if self.out.next_is_live() => {
                s.next_again = Some(now + Duration::from_secs(3600));
                return self.out.put_next(None);
            }
            Some((_, None)) => return,
            Some((_, Some(trouble))) => {
                // It gets another chance now, and the last one when its turn comes
                s.next_again = Some(now + Duration::from_secs(if trouble.refused { 3600 } else { 15 }));
                return self.out.put_next(None);
            }
            None => {}
        }
        let Some(entry) = self.plan(s).map(|index| s.queue.songs[index].clone()) else { return };
        let from = self.resume_at(s, &entry);
        match self.around.load(&entry) {
            Ok(load) => self.out.put_next(Some(self.deck(&entry, Held::new(load), from))),
            Err(_) => s.next_again = Some(now + Duration::from_secs(3600)),
        }
    }

    fn look_for_similar(&self, s: &mut Session, entry: &Entry) {
        if s.looking || !s.queue.runs_out() || s.look_again.is_some_and(|at| at > Instant::now()) {
            return;
        }
        if s.looked.insert(entry.id.clone()) {
            s.looking = true;
            s.lookup += 1;
            self.around.look_for_similar(entry.song.clone(), s.lookup);
        } else if s.waiting {
            // It was asked and gave nothing
            self.nothing_follows(s, "No more related songs found. Add songs to the queue or try again.".into());
        }
    }

    fn nothing_follows(&self, s: &mut Session, why: String) {
        (s.waiting, s.intent, s.look_tries) = (false, false, 0);
        self.out.pause(true);
        s.messages.push(why);
        s.version += 1;
    }

    /// In seconds. Zero for a live stream, which has no end, and while it isn't known.
    fn length(&self, entry: &Entry) -> f64 {
        if self.out.is_live() {
            return 0.0;
        }
        match end_of(entry) {
            Some(end) => end - start_of(entry),
            None => self.out.song().and_then(|song| song.load().seconds()).unwrap_or(entry.duration),
        }
    }

    /// For the screens, which show the messages. Nobody else may take them.
    pub fn status(&self) -> Status {
        let messages = std::mem::take(&mut self.session().messages);
        Status { messages, ..self.glance() }
    }

    /// What plays, without the messages
    pub fn glance(&self) -> Status {
        let s = self.session();
        let song = s.queue.current().cloned();
        let look = self.out.now().filter(|look| song.as_ref().is_some_and(|song| song.key == look.key));
        let elapsed = look.as_ref().zip(song.as_ref()).map_or(0.0, |(look, song)| (look.at - start_of(song)).max(0.0));
        // Before anything played, an audiobook shows where it will go on
        let kept = song.as_ref().filter(|song| song.book && look.is_none()).and_then(|song| Some(s.positions.get(&song.id)? - start_of(song)));
        Status {
            version: s.version,
            playing: s.intent,
            loading: s.intent && (s.waiting || look.as_ref().is_none_or(|look| look.ahead == 0.0 && !look.over)),
            elapsed: kept.unwrap_or(elapsed),
            duration: song.as_ref().map_or(0.0, |song| self.length(song)),
            sleep: s.sleep,
            at: s.queue.at,
            messages: Vec::new(),
            song: song.map(|song| song.song),
        }
    }
}

/// What went wrong, written as a sentence of its own
fn sentence(text: &str) -> String {
    let mut letters = text.trim().trim_end_matches('.').chars();
    letters.next().map_or(String::new(), |first| first.to_uppercase().chain(letters).chain(['.']).collect())
}

/// A number below `below`, good enough for shuffling
fn random(below: usize) -> usize {
    use std::hash::{BuildHasher, Hasher};
    let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
    hasher.write_usize(below);
    (hasher.finish() % below.max(1) as u64) as usize
}
