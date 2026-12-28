//! Shows on Discord what plays, through the socket that Discord opens on this computer

use serde_json::{json, Value};
use std::io::{ErrorKind, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use timbre_core::{Core, Kind, Song, Status};

const NOT: &str = "Not connected";
/// Discord takes no more than about one change in four seconds
const PAUSE: Duration = Duration::from_millis(4500);

#[derive(Default)]
struct State {
    id: String,
    on: bool,
    status: String,
    /// Goes up with every new connection, so that an older one ends
    turn: u64,
}

pub struct Discord {
    state: Mutex<State>,
    core: Weak<Core>,
}

pub fn is_id(id: &str) -> bool {
    (16..=22).contains(&id.len()) && id.bytes().all(|letter| letter.is_ascii_digit())
}

impl Discord {
    /// `kept` is what `kept` gave when Timbre ran before
    pub fn new(core: &Arc<Core>, kept: &Value) -> Arc<Discord> {
        let id = kept["clientId"].as_str().filter(|id| is_id(id)).unwrap_or_default().to_string();
        let discord = Arc::new(Discord { state: Mutex::new(State { status: NOT.into(), id, ..State::default() }), core: Arc::downgrade(core) });
        if kept["discordOn"] == true {
            let _ = discord.connect("");
        }
        discord
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|broken| broken.into_inner())
    }

    pub fn kept(&self) -> Value {
        let state = self.state();
        json!({ "clientId": state.id, "discordOn": state.on })
    }

    /// For the screens
    pub fn shown(&self) -> Value {
        let state = self.state();
        json!({ "on": state.on, "known": !state.id.is_empty(), "status": state.status, "connected": state.status == CONNECTED })
    }

    /// With no id, the one from before
    pub fn connect(self: &Arc<Self>, id: &str) -> Result<(), String> {
        let mut state = self.state();
        let id = if id.is_empty() { state.id.clone() } else { id.trim().into() };
        if !is_id(&id) {
            return Err("Enter a Discord application ID.".into());
        }
        state.turn += 1;
        (state.id, state.on, state.status) = (id.clone(), true, "Connecting to Discord…".into());
        let (mine, turn) = (self.clone(), state.turn);
        std::thread::spawn(move || mine.stay(&id, turn));
        Ok(())
    }

    pub fn disconnect(&self) {
        let mut state = self.state();
        state.turn += 1;
        (state.on, state.status) = (false, NOT.into());
    }

    fn say(&self, turn: u64, status: String) -> bool {
        let mut state = self.state();
        if state.turn == turn {
            state.status = status;
        }
        state.turn == turn
    }

    /// Keeps the connection until another one is wanted, or none
    fn stay(&self, id: &str, turn: u64) {
        let mut tries = 0;
        while self.state().turn == turn {
            if let Some(mut line) = Line::open(id) {
                tries = 0;
                if self.say(turn, CONNECTED.into()) {
                    self.follow(&mut line, turn);
                }
                // The last thing shown would stay there
                let _ = line.show(Value::Null);
            }
            tries += 1;
            let wait = if tries <= 5 { 10 } else { 60 };
            if !self.say(turn, format!("Waiting for Discord · retrying in {wait}s")) {
                return;
            }
            let until = Instant::now() + Duration::from_secs(wait);
            while Instant::now() < until && self.state().turn == turn {
                std::thread::sleep(Duration::from_millis(500));
            }
        }
    }

    fn follow(&self, line: &mut Line, turn: u64) {
        let (mut shown, mut start, mut sent) = (Value::Null, 0, None::<Instant>);
        while self.state().turn == turn {
            let Some(core) = self.core.upgrade() else { return };
            let hide_books = core.choice("discordHideBooks") != false;
            let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as i64;
            let (activity, from) = activity(&core.player.glance(), hide_books, now);
            drop(core);
            // The clock runs on by itself, so only a jump counts
            let mut same = activity.clone();
            same["timestamps"] = Value::Null;
            let changed = same != shown || (from - start).abs() > 2000;
            if changed && sent.is_none_or(|sent| sent.elapsed() >= PAUSE) {
                if line.show(activity).is_err() {
                    return;
                }
                (shown, start, sent) = (same, from, Some(Instant::now()));
            }
            if !line.alive() {
                return;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    }
}

const CONNECTED: &str = "Connected to Discord";

/// Discord wants at least two letters, and at most 128
fn within(text: &str) -> String {
    let text: String = text.chars().take(128).collect();
    format!("{text:2}")
}

/// What Discord shows, and when the song would have begun: both times in milliseconds since 1970
fn activity(status: &Status, hide_books: bool, now: i64) -> (Value, i64) {
    let Some(song) = status.song.as_deref().filter(|_| status.playing) else {
        return (json!({ "type": 2, "details": "Timbre is paused", "state": "Nothing playing", "instance": false }), 0);
    };
    if song.book && hide_books {
        return (json!({ "type": 2, "details": "Listening to an audiobook", "state": "Timbre", "instance": false }), 0);
    }
    let mut activity = json!({ "type": 2, "status_display_type": 1, "details": within(&song.title), "state": within(&song.artist), "instance": false });
    let mut assets = json!({});
    // Only pictures that are online already: one from a file stays on this computer
    if let Some(picture) = [&song.artwork, &song.source_artwork].into_iter().find(|picture| picture.starts_with("https://")) {
        assets["large_image"] = picture.clone().into();
    }
    if !song.album.is_empty() {
        assets["large_text"] = within(&song.album).into();
    }
    activity["assets"] = assets;
    let mut start = 0;
    if status.duration > 0.0 {
        start = now - (status.elapsed.clamp(0.0, status.duration) * 1000.0) as i64;
        activity["timestamps"] = json!({ "start": start, "end": start + (status.duration * 1000.0) as i64 });
    }
    if let Some(id) = address_of(song) {
        activity["buttons"] = json!([{ "label": "Listen on YouTube", "url": format!("https://music.youtube.com/watch?v={id}") }]);
    }
    (activity, start)
}

fn address_of(song: &Song) -> Option<&str> {
    (song.kind == Kind::Youtube).then_some(&song.id)
}

/// The connection to Discord
struct Line {
    socket: UnixStream,
    number: u64,
}

fn sockets() -> Vec<PathBuf> {
    let folders: Vec<PathBuf> = ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"].iter().filter_map(std::env::var_os).map(PathBuf::from).chain(["/tmp".into()]).collect();
    // Beside the usual place, where Flatpak and Snap put it
    let inside = ["", "app/com.discordapp.Discord", "snap.discord", ".flatpak/com.discordapp.Discord/xdg-run"];
    folders.iter().flat_map(|folder| inside.iter().map(|inside| folder.join(inside))).flat_map(|folder| (0..10).map(move |number| folder.join(format!("discord-ipc-{number}")))).collect()
}

impl Line {
    fn open(id: &str) -> Option<Line> {
        sockets().into_iter().find_map(|path| Line::with(UnixStream::connect(path).ok()?, id))
    }

    fn with(socket: UnixStream, id: &str) -> Option<Line> {
        socket.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
        socket.set_write_timeout(Some(Duration::from_secs(5))).ok()?;
        let mut line = Line { socket, number: 0 };
        line.send(0, &json!({ "v": 1, "client_id": id })).ok()?;
        let (kind, answer) = line.read().ok()?;
        (kind == 1 && answer["evt"] == "READY").then_some(line)
    }

    fn send(&mut self, kind: u32, about: &Value) -> std::io::Result<()> {
        let text = about.to_string();
        self.socket.write_all(&[&kind.to_le_bytes()[..], &(text.len() as u32).to_le_bytes(), text.as_bytes()].concat())
    }

    fn read(&mut self) -> std::io::Result<(u32, Value)> {
        let mut head = [0; 8];
        self.socket.read_exact(&mut head)?;
        let number = |at: usize| u32::from_le_bytes(head[at..at + 4].try_into().unwrap());
        if number(4) > 1 << 20 {
            return Err(ErrorKind::InvalidData.into());
        }
        let mut text = vec![0; number(4) as usize];
        self.socket.read_exact(&mut text)?;
        Ok((number(0), serde_json::from_slice(&text).unwrap_or_default()))
    }

    fn show(&mut self, activity: Value) -> std::io::Result<()> {
        self.number += 1;
        self.send(1, &json!({ "cmd": "SET_ACTIVITY", "args": { "pid": std::process::id(), "activity": activity }, "nonce": self.number.to_string() }))?;
        self.read().map(drop)
    }

    /// Reads what Discord says by itself, and notices when it is gone
    fn alive(&mut self) -> bool {
        let _ = self.socket.set_nonblocking(true);
        let answer = self.socket.read(&mut [0; 4096]);
        let _ = self.socket.set_nonblocking(false);
        match answer {
            Ok(size) => size > 0,
            Err(why) => why.kind() == ErrorKind::WouldBlock,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn playing(song: Song) -> Status {
        Status { playing: true, elapsed: 10.0, duration: 60.0, song: Some(song.into()), ..Status::default() }
    }

    #[test]
    fn what_is_shown() {
        let song = Song { id: "dQw4w9WgXcQ".into(), kind: Kind::Youtube, title: "S".into(), artist: "Ada".into(), album: "First".into(), artwork: "https://a.example/1.jpg".into(), ..Song::default() };
        let (shown, start) = activity(&playing(song.clone()), true, 100_000);
        assert_eq!((start, &shown["timestamps"]), (90_000, &json!({ "start": 90_000, "end": 150_000 })));
        assert_eq!((&shown["details"], &shown["state"], &shown["assets"]), (&json!("S "), &json!("Ada"), &json!({ "large_image": "https://a.example/1.jpg", "large_text": "First" })));
        assert_eq!(shown["buttons"][0]["url"], "https://music.youtube.com/watch?v=dQw4w9WgXcQ");
        let own = Song { kind: Kind::Local, artwork: "/cover/local:1".into(), ..song.clone() };
        let shown = activity(&playing(own), true, 0).0;
        assert!(shown["buttons"].is_null() && shown["assets"]["large_image"].is_null());
        assert_eq!(activity(&Status { playing: false, ..playing(song) }, true, 0).0["details"], "Timbre is paused");
    }

    #[test]
    fn a_book_stays_private_if_the_user_wants_that() {
        let book = playing(Song { title: "Secret".into(), book: true, ..Song::default() });
        assert!(!activity(&book, true, 0).0.to_string().contains("Secret"));
        assert!(activity(&book, false, 0).0.to_string().contains("Secret"));
    }

    #[test]
    fn talks_the_way_discord_does() {
        let (ours, mut theirs) = UnixStream::pair().unwrap();
        let discord = std::thread::spawn(move || {
            let mut heard = Vec::new();
            for answer in [r#"{"evt":"READY"}"#, "{}"] {
                let mut head = [0; 8];
                theirs.read_exact(&mut head).unwrap();
                let mut text = vec![0; u32::from_le_bytes(head[4..].try_into().unwrap()) as usize];
                theirs.read_exact(&mut text).unwrap();
                heard.push((head[0], serde_json::from_slice::<Value>(&text).unwrap()));
                theirs.write_all(&[&1u32.to_le_bytes()[..], &(answer.len() as u32).to_le_bytes(), answer.as_bytes()].concat()).unwrap();
            }
            heard
        });
        let mut line = Line::with(ours, "1234567890123456").unwrap();
        line.show(json!({ "type": 2 })).unwrap();
        let heard = discord.join().unwrap();
        assert_eq!(heard[0], (0, json!({ "v": 1, "client_id": "1234567890123456" })));
        assert_eq!((heard[1].0, &heard[1].1["cmd"], &heard[1].1["args"]["activity"]), (1, &json!("SET_ACTIVITY"), &json!({ "type": 2 })));
        assert!(!line.alive(), "the other end is gone");
        assert!(is_id("1234567890123456") && !is_id("12") && !is_id("12345678901234567x"));
    }
}
