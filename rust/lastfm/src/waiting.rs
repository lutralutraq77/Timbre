//! Keeps the songs that Last.fm has not accepted yet, in the file of today's app for computers

use crate::{ask, Account, Web};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Last.fm refuses what was heard more than two weeks ago
const OLDEST: u64 = 14 * 86400;
const MOST: usize = 5000;
/// After so many seconds it is tried again
const PAUSES: [u64; 5] = [60, 300, 900, 3600, 21600];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Play {
    user: String,
    artist: String,
    track: String,
    #[serde(default)]
    album: String,
    /// When it began, in seconds since 1970
    timestamp: u64,
}

#[derive(Debug, PartialEq)]
enum No {
    /// It may work later
    Later,
    /// Only a new connection helps
    Account,
    /// This one is never accepted
    Never,
}

pub struct Waiting {
    file: PathBuf,
    plays: Vec<Play>,
    tries: usize,
    /// In seconds since 1970
    next: u64,
    blocked: bool,
}

impl Waiting {
    pub fn open(file: PathBuf) -> Waiting {
        let all: Vec<serde_json::Value> = std::fs::read(&file).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
        let plays = all.into_iter().filter_map(|play| serde_json::from_value(play).ok()).collect();
        Waiting { file, plays, tries: 0, next: 0, blocked: false }
    }

    fn save(&self) -> std::io::Result<()> {
        let new = self.file.with_extension("json.new");
        std::fs::write(&new, serde_json::to_vec(&self.plays)?)?;
        std::fs::rename(new, &self.file)
    }

    /// Written down before it is sent, so that nothing is lost without a connection
    pub fn add(&mut self, account: &Account, song: &timbre_library::Song, since: u64) {
        self.plays.push(Play { user: account.username.clone(), artist: song.artist.clone(), track: song.title.clone(), album: song.album.clone(), timestamp: since });
        let extra = self.plays.len().saturating_sub(MOST);
        self.plays.drain(..extra);
        self.next = 0;
        let _ = self.save();
    }

    /// There is a new connection
    pub fn again(&mut self) {
        (self.tries, self.next, self.blocked) = (0, 0, false);
    }

    /// The next one to send, if it is time. Give the answer to `answered`.
    fn due(&mut self, account: &Account, now: u64) -> Option<Play> {
        self.plays.retain(|play| play.timestamp + OLDEST > now);
        if self.blocked || now < self.next {
            return None;
        }
        self.plays.iter().find(|play| play.user == account.username).cloned()
    }

    /// Whether to go on with the next
    fn answered(&mut self, play: &Play, answer: Result<(), No>, now: u64) -> bool {
        match answer {
            Err(No::Later) => {
                self.next = now + PAUSES[self.tries.min(PAUSES.len() - 1)];
                self.tries += 1;
                return false;
            }
            Err(No::Account) => {
                self.blocked = true;
                return false;
            }
            Ok(()) | Err(No::Never) => {}
        }
        self.tries = 0;
        self.plays.retain(|other| other != play);
        let _ = self.save();
        true
    }

    /// What the user has to know
    pub fn trouble(&self) -> &'static str {
        if self.blocked { "Last.fm no longer accepts this connection. Disconnect, then connect again; waiting plays are kept." } else { "" }
    }
}

async fn send(web: &impl Web, account: &Account, play: &Play) -> Result<(), No> {
    let since = play.timestamp.to_string();
    let mut values = vec![("sk", account.session.as_str()), ("artist", &play.artist), ("track", &play.track), ("timestamp", &since)];
    if !play.album.is_empty() {
        values.push(("album", &play.album));
    }
    let (status, answer) = ask(web, &account.api_key, &account.api_secret, "track.scrobble", &values).await.map_err(|_| No::Later)?;
    match answer.as_ref().map(|answer| answer["error"].as_u64()) {
        Some(None) if (200..300).contains(&status) => Ok(()),
        Some(Some(4 | 9 | 10 | 13 | 14 | 15 | 26)) => Err(No::Account),
        None | Some(None | Some(8 | 11 | 16 | 29)) => Err(No::Later),
        Some(Some(_)) => Err(No::Never),
    }
}

/// Sends what waits. `waiting` is only held between the questions, never during one.
pub async fn flush(web: &impl Web, account: &Account, waiting: &std::sync::Mutex<Waiting>, now: u64) {
    let hold = || waiting.lock().unwrap_or_else(|broken| broken.into_inner());
    loop {
        let Some(play) = hold().due(account, now) else { return };
        let answer = send(web, account, &play).await;
        if !hold().answered(&play, answer, now) {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::future::Future;
    use crate::Answer;
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
    use std::sync::Mutex;
    use std::task::{Context, Poll, Waker};
    use timbre_library::Song;

    /// Answers the same to everything, and counts how often
    struct LastFm(u16, &'static str, AtomicUsize);

    impl Web for LastFm {
        async fn post(&self, _: &[(&str, &str)]) -> Result<Answer, String> {
            self.2.fetch_add(1, SeqCst);
            if self.0 == 0 { Err("no internet".into()) } else { Ok(Answer { status: self.0, body: self.1.into() }) }
        }
    }

    fn account() -> Account {
        Account { api_key: "a".repeat(32), api_secret: "b".repeat(32), session: "key".into(), username: "me".into() }
    }
    fn song(id: &str) -> Song {
        Song { id: id.into(), artist: "Ada".into(), title: id.into(), ..Song::default() }
    }

    #[test]
    fn plays_wait_until_last_fm_takes_them() {
        let file = std::env::temp_dir().join(format!("timbre-waiting-{}.json", std::process::id()));
        // As today's app wrote it, with one that is too old
        std::fs::write(&file, format!(r#"[{{"user":"{0}","artist":"A","track":"Old","timestamp":5}},{{"user":"{0}","artist":"A","track":"Kept","album":"","timestamp":1700000000}},"damaged"]"#, account().username)).unwrap();
        let now = 1_700_000_100;
        let waiting = Mutex::new(Waiting::open(file.clone()));
        waiting.lock().unwrap().add(&account(), &song("x"), now - 50);
        let flush = |status, body, now| {
            let (web, account) = (LastFm(status, body, AtomicUsize::new(0)), account());
            let done = std::pin::pin!(flush(&web, &account, &waiting, now)).poll(&mut Context::from_waker(Waker::noop()));
            assert_eq!(done, Poll::Ready(()));
            web.2.load(SeqCst)
        };
        assert_eq!(flush(0, "", now), 1, "not reached");
        assert_eq!(flush(200, "{}", now + 30), 0, "too soon");
        assert_eq!(flush(403, r#"{"error":9}"#, now + 61), 1);
        assert!(waiting.lock().unwrap().trouble().contains("connect again"));
        assert_eq!(flush(200, "{}", now + 5000), 0, "waits for a new connection");
        // Also after starting again
        *waiting.lock().unwrap() = Waiting::open(file.clone());
        assert_eq!(flush(200, "{}", now + 5000), 2);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "[]");
        // One that is never accepted doesn't hold up the others
        waiting.lock().unwrap().add(&account(), &song("y"), now);
        assert_eq!(flush(400, r#"{"error":6}"#, now + 6000), 1);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "[]");
        std::fs::remove_file(file).unwrap();
    }
}
