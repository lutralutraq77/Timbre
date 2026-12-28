//! Decides when a song counts as heard.

use timbre_library::Song;

/// What Last.fm should know
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Started(Song),
    /// The song was heard long enough. It began `since`, in seconds since 1970.
    Heard { song: Song, since: u64 },
}

/// Call `update` at least once a second while a song plays: longer pauses between the calls don't
/// count as listening.
#[derive(Debug, Default)]
pub struct Listening {
    id: String,
    /// In seconds
    pub(crate) heard: f64,
    since: u64,
    /// In milliseconds since 1970
    last: u64,
    sent: bool,
}

impl Listening {
    /// `song` is the one that plays or is paused, `duration` its length in seconds as the player
    /// knows it, 0 if it doesn't. `now` is in milliseconds since 1970.
    pub fn update(&mut self, song: Option<&Song>, playing: bool, duration: f64, now: u64) -> Option<Event> {
        let Some(song) = song.filter(|_| playing) else {
            self.last = now;
            return None;
        };
        if self.id != song.id {
            *self = Listening { id: song.id.clone(), since: now / 1000, last: now, ..Listening::default() };
            return (!song.book).then(|| Event::Started(song.clone()));
        }
        self.heard += (now.saturating_sub(self.last) as f64 / 1000.0).min(2.0);
        self.last = now;
        let enough = duration > 30.0 && self.heard >= (duration / 2.0).min(240.0);
        if song.book || self.sent || !enough {
            return None;
        }
        self.sent = true;
        Some(Event::Heard { song: song.clone(), since: self.since })
    }
}
