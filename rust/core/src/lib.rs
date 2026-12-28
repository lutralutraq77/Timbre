//! Timbre without its screens: what the buttons do, what plays, and everything that is remembered.
//! The screens talk to it in two ways, both with a name and JSON: `tell` answers at once, `ask` may
//! take a while because it goes to YouTube Music.

mod decode;
mod downloading;
mod files;
mod load;
pub mod music;
mod output;
mod player;
mod scrobbling;
mod store;

pub use music::byline;
pub use player::{Player, Sleep, Status};

use downloading::Downloading;
use load::{Load, Trouble};
use music::Music;
use output::Output;
use player::Around;
use playback_engine::{Engine, Options};
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::Instant;
use scrobbling::Scrobbling;
use store::{Changes, Store};
use timbre_downloads::{Cache, Downloads};
use timbre_library::{ArtistRef, Kind, Repeat, Song};

type Result<T> = std::result::Result<T, String>;

pub struct Core {
    runtime: tokio::runtime::Runtime,
    engine: Arc<Engine>,
    music: Arc<Music>,
    store: Arc<Store>,
    out: Arc<Output>,
    downloading: Arc<Downloading>,
    cache: Arc<Cache>,
    pub scrobbling: Arc<Scrobbling>,
    work: files::Work,
    /// Where the app keeps downloaded and imported songs
    audio: PathBuf,
    /// For what may be lost
    scratch: PathBuf,
    pub player: Arc<Player>,
    log: Arc<Log>,
    /// For the user, from parts that aren't the player
    notices: Arc<Mutex<Vec<String>>>,
}

/// What happened, for finding out why a song stopped. It holds titles, but no addresses.
pub struct Log {
    start: Instant,
    lines: Mutex<std::collections::VecDeque<String>>,
}

impl Log {
    pub fn add(&self, text: impl AsRef<str>) {
        let seconds = self.start.elapsed().as_secs();
        let mut lines = self.lines.lock().unwrap();
        lines.push_back(format!("{:02}:{:02}:{:02} {}", seconds / 3600, seconds / 60 % 60, seconds % 60, text.as_ref()));
        if lines.len() > 2000 {
            lines.pop_front();
        }
    }
    pub fn text(&self) -> String {
        self.lines.lock().unwrap().iter().cloned().collect::<Vec<_>>().join("\n")
    }
}

/// The player's way to the rest
struct Surroundings {
    runtime: tokio::runtime::Handle,
    engine: Arc<Engine>,
    music: Arc<Music>,
    store: Arc<Store>,
    log: Arc<Log>,
    folder: PathBuf,
    cache: Arc<Cache>,
    player: Arc<OnceLock<Weak<Player>>>,
}

impl Around for Surroundings {
    fn load(&self, song: &Song) -> std::result::Result<Arc<Load>, Trouble> {
        if let Some(file) = std::env::var_os("TIMBRE_STAND_IN").filter(|_| song.kind == Kind::Youtube) {
            return Load::local(Path::new(&file)); // for trying it where YouTube can't be reached
        }
        if song.kind == Kind::Youtube {
            if let Some(path) = self.store.download_of(&song.id).or_else(|| self.cache.get(&song.id)) {
                if let Ok(load) = Load::local(&path) {
                    return Ok(load);
                }
            }
            let (runtime, cache, id) = (self.runtime.clone(), self.cache.clone(), song.id.clone());
            let keep = move |load| drop(runtime.spawn(async move { cache.keep(&files::Played(load), &id).await }));
            return Load::online(&self.runtime, self.engine.clone(), song, &self.folder, keep);
        }
        let path = self.store.path(&song.id).ok_or(Trouble { text: "This file is not on this device.".into(), refused: true })?;
        Load::local(&path)
    }

    fn look_for_similar(&self, song: Arc<Song>, turn: u64) {
        let (music, store, player) = (self.music.clone(), self.store.clone(), self.player.clone());
        self.runtime.spawn(async move {
            let found = match music.related(&song).await {
                Ok(songs) if !songs.is_empty() => Ok(songs),
                // Music that is on this device can go on without a connection
                found => Some(store.local_music(&song)).filter(|own| !own.is_empty()).map_or(found, Ok),
            };
            if let Some(player) = player.get().and_then(Weak::upgrade) {
                player.found_similar(turn, found);
            }
        });
    }

    fn log(&self, line: String) {
        self.log.add(line);
    }
    fn count(&self, song: &Song) {
        self.store.count(&song.id);
    }
    fn keep_position(&self, song: &Song, position: Option<f64>) {
        // A finished chapter keeps its end, so that its book knows it was heard
        let end = if song.end_time > song.start_time { song.end_time } else { song.start_time.max(0.0) + song.duration };
        self.store.keep_position(&song.id, position.or(Some(end).filter(|end| *end > 0.0)));
    }
}

impl Core {
    /// `folder` holds the library, `scratch` whatever may be lost
    pub fn start(folder: &Path, scratch: &Path) -> Result<Core> {
        Self::with(folder, scratch, Output::natural_rate())
    }

    fn with(folder: &Path, scratch: &Path, rate: u32) -> Result<Core> {
        let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().map_err(|e| e.to_string())?;
        let engine = {
            let _inside = runtime.enter();
            Arc::new(Engine::new(Options::default()).map_err(|e| e.to_string())?)
        };
        let http = reqwest::Client::builder().connect_timeout(std::time::Duration::from_secs(8)).build().map_err(|e| e.to_string())?;
        let music = Arc::new(Music::new(http.clone()));
        let store = Arc::new(Store::open(folder)?);
        let audio = folder.join("audio");
        let (downloads, cache) = (Downloads::open(&audio)?, Arc::new(Cache::open(scratch.join("desktop-audio"), store.cache_mb())?));
        let log = Arc::new(Log { start: Instant::now(), lines: Mutex::default() });
        let out = Output::new(rate);
        let link = Arc::new(OnceLock::new());
        let around = Surroundings { runtime: runtime.handle().clone(), engine: engine.clone(), music: music.clone(), store: store.clone(), log: log.clone(), folder: scratch.join("playing"), cache: cache.clone(), player: link.clone() };
        let player = Player::new(Box::new(around), out.clone());
        let _ = link.set(Arc::downgrade(&player));
        let downloading = Downloading::new(downloads, cache.clone(), engine.clone(), store.clone());
        let core = Core { runtime, engine, music, store, out, downloading, cache, scrobbling: Scrobbling::new(http), work: files::Work::default(), audio, scratch: scratch.into(), player, log, notices: Arc::default() };
        core.restore();
        Ok(core)
    }

    fn restore(&self) {
        let (queue, at, choices, positions) = self.store.played();
        self.player.restore(queue, at, &choices, positions);
        self.out.choose(&self.store.output());
        self.cache.set_limit(self.store.cache_mb());
    }

    /// Starts the sound, and gets the first song's way ready
    pub fn run(&self) {
        let log = self.log.clone();
        let notices = self.notices.clone();
        self.out.open(move |line| log.add(line), move |text| notices.lock().unwrap().push(text));
        self.player.run();
        self.store.clone().run(self.player.clone());
        let engine = self.engine.clone();
        self.runtime.spawn(async move { engine.prepare().await });
        self.runtime.spawn(self.scrobbling.clone().follow(self.player.clone()));
    }

    /// Asks Last.fm, and gives the address to open in the browser
    pub fn lastfm_connect(&self, key: &str, secret: &str) -> Result<String> {
        self.runtime.block_on(self.scrobbling.connect(key, secret))
    }
    /// After the user said yes there: the account, to be kept safe
    pub fn lastfm_finish(&self) -> Result<Value> {
        self.runtime.block_on(self.scrobbling.finish())
    }

    /// Is something going on besides playing, that must not be cut short?
    pub fn busy(&self) -> bool {
        self.downloading.busy() || self.work.busy()
    }

    pub fn log(&self) -> &Log {
        &self.log
    }

    /// Takes over the library in another folder, as saved by today's Timbre, in place of this one's
    pub fn take_over(&self, folder: &Path) -> Result<String> {
        self.player.pause(true);
        self.out.clear();
        let report = self.store.take_over(folder)?;
        self.restore();
        Ok(report)
    }

    /// What answers at once
    pub fn tell(&self, name: &str, about: &str) -> Result<Value> {
        #[derive(Deserialize)]
        struct Play {
            songs: Vec<Song>,
            at: usize,
        }
        #[derive(Deserialize)]
        struct Choose {
            shuffle: Option<bool>,
            repeat: Option<Repeat>,
            autoplay: Option<bool>,
        }
        let player = &self.player;
        match name {
            "state" => return Ok(self.state(read(about)?)),
            "library" => return self.store.whole(),
            "play" => {
                let Play { songs, at } = read(about)?;
                player.play(songs.into_iter().map(|song| self.store.full(song)).collect(), at);
            }
            "playAt" => player.play_at(read(about)?),
            "pause" => player.pause(read(about)?),
            "toggle" => player.toggle(),
            "next" => player.next(),
            "previous" => player.previous(),
            "seek" => player.seek(read(about)?),
            "playNext" => player.play_next(self.store.full(read(about)?)),
            "enqueue" => player.enqueue(self.store.full(read(about)?)),
            "remove" => player.remove(read(about)?),
            "choose" => {
                let Choose { shuffle, repeat, autoplay } = read(about)?;
                player.choose(shuffle, repeat, autoplay);
            }
            "volume" => player.set_volume(read(about)?),
            "sleep" => player.sleep(read(about)?),
            "download" => self.downloading.begin(self.runtime.handle(), read(about)?),
            "cancelDownload" => self.downloading.cancel(&read::<String>(about)?),
            "deleteDownload" => {
                let id: String = read(about)?;
                self.store.delete_download(&id, &self.audio)?;
                player.forget(&id);
            }
            "save" => {
                self.store.save(read::<Changes>(about)?);
                self.cache.set_limit(self.store.cache_mb());
            }
            "clearCache" => drop(self.cache.clear()),
            "cancelExport" => self.work.cancel_export(),
            "output" => {
                let id: String = read(about)?;
                self.out.choose(&id);
                self.store.set_output(&id);
            }
            _ => return Err(format!("Timbre doesn't know \"{name}\".")),
        }
        self.store.changed();
        Ok(Value::Null)
    }

    /// `seen` is the version of the queue that the screens have: they get it again only when it changed
    fn state(&self, seen: Option<u64>) -> Value {
        let status = self.player.status();
        let mut state = json!(status);
        if seen != Some(status.version) {
            let (shuffle, repeat, autoplay) = self.player.choices();
            let (version, songs, at) = self.player.queue();
            state["version"] = version.into();
            state["queue"] = json!({ "songs": songs.iter().map(|song| &**song).collect::<Vec<_>>(), "at": at, "shuffle": shuffle, "repeat": repeat, "autoplay": autoplay });
        }
        state["library"] = self.store.version().into();
        state["export"] = json!(self.work.export());
        state["lastfm"] = self.scrobbling.shown();
        state["jobs"] = json!(self.downloading.all());
        if let Some(messages) = state["messages"].as_array_mut() {
            messages.extend(self.downloading.messages().into_iter().map(Value::from));
            messages.extend(self.notices.lock().unwrap().drain(..).chain(self.store.trouble()).map(Value::from));
        }
        if let Some(song) = &status.song {
            state["plays"] = self.store.plays(&song.id).into();
        }
        state
    }

    /// What has to ask YouTube Music. Waits for the answer, so don't call it where the screens are drawn.
    pub fn ask(&self, name: &str, about: &str) -> Result<Value> {
        match name {
            "cache" => {
                let status = self.cache.status();
                return Ok(json!([status.bytes, status.tracks]));
            }
            "outputs" => return Ok(json!(Output::devices())),
            _ => {}
        }
        let music = &self.music;
        self.runtime.block_on(async {
            Ok(match name {
                "search" => {
                    let words: String = read(about)?;
                    match music::song_in_link(&words) {
                        // The song itself, and what it is called, come from its own radio
                        Some(id) => json!(music.search(&id).await.map(|mut found| {
                            found.songs.retain(|song| song.id == id);
                            found.artists.clear();
                            found.albums.clear();
                            if found.songs.is_empty() {
                                found.songs.push(Song { artwork: format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg"), title: "YouTube song".into(), artist: "YouTube Music".into(), id, ..Song::default() });
                            }
                            found
                        })?),
                        None => json!(music.search(&words).await?),
                    }
                }
                "suggest" => json!(music.suggest(&read::<String>(about)?).await?),
                "related" => json!(music.related(&read(about)?).await?),
                "artist" => json!(music.artist_page(&read::<ArtistRef>(about)?).await?),
                "artistFace" => json!(music.artist_face(&read::<ArtistRef>(about)?).await?),
                "artistSongs" => json!(music.artist_songs(&read::<String>(about)?).await?),
                "album" => json!(music.album_page(&read::<String>(about)?).await?),
                _ => return Err(format!("Timbre doesn't know \"{name}\".")),
            })
        })
    }

    /// Writes down what isn't saved yet
    pub fn save(&self) {
        self.store.write(&self.player);
    }
}

fn read<T: DeserializeOwned>(about: &str) -> Result<T> {
    serde_json::from_str(about).map_err(|e| format!("Timbre didn't understand itself: {e}"))
}

#[cfg(test)]
mod tests;
