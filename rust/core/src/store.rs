//! The library on this device, in the files of today's app, and what changes in it

use crate::music;
use crate::player::Player;
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use timbre_convert::zip::{Sum, Zip};
use timbre_library::{open, Kind, Opened, Playing, Playlist, Saved, Song, Songs};

pub struct Store {
    folder: PathBuf,
    library: Mutex<Opened>,
    unsaved: AtomicBool,
    /// Goes up when songs came or went, so the screens read the library again
    version: AtomicU64,
    writing: Mutex<()>,
    /// Why the library couldn't be written, until the user was told
    trouble: Mutex<Option<String>>,
    failing: AtomicBool,
    /// Where the files are could not be written yet
    files_unsaved: AtomicBool,
}

/// What the screens changed. Only what is there counts.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[derive(Default)]
pub struct Changes {
    favourites: Option<Vec<Song>>,
    playlists: Option<Vec<Playlist>>,
    search_history: Option<Vec<String>>,
    volume: Option<f64>,
    theme: Option<String>,
    css_live: Option<String>,
    /// "Sidebar" or "Top bar", on a computer
    nav_model: Option<String>,
    /// On a computer: no titles of audiobooks for Discord
    discord_hide_books: Option<bool>,
    cache_mb: Option<f64>,
    /// What is known about artists, by their name in the library. It adds to what was known.
    artist_metadata: Option<Map<String, Value>>,
}

fn empty() -> Opened {
    Opened { saved: Saved::default(), files: BTreeMap::new(), downloads: BTreeMap::new(), differences: Vec::new() }
}

/// The new songs in a list that keeps the entries it couldn't read
fn replace(list: &mut Songs, songs: Vec<Song>, known: &HashMap<String, Song>) {
    let before: HashMap<String, Song> = std::mem::take(&mut list.songs).into_iter().map(|song| (song.id.clone(), song)).collect();
    list.songs = songs.into_iter().map(|song| before.get(&song.id).or(known.get(&song.id)).cloned().unwrap_or(song)).collect();
}

/// Every song that is written down somewhere, with all that is known about it
fn known(saved: &Saved) -> HashMap<String, Song> {
    let lists = saved.playlists.iter().map(|list| &list.tracks).chain([&saved.queue, &saved.favourites, &saved.library]);
    lists.flat_map(|list| &list.songs).map(|song| (song.id.clone(), song.clone())).collect()
}

/// Today's app saves the songs that autoplay brought with YouTube's whole line as their artist, such as
/// "Queen • 2.1B views • 14M likes". That made an artist of every song. The line stays, for the lock screen.
fn with_artists(mut library: Opened) -> Opened {
    let saved = &mut library.saved;
    let lists = saved.playlists.iter_mut().map(|list| &mut list.tracks).chain([&mut saved.queue, &mut saved.favourites, &mut saved.library]);
    for song in lists.flat_map(|list| &mut list.songs).filter(|song| song.kind == Kind::Youtube || !song.source_id.is_empty()) {
        if let Some(name) = music::artist_in(&song.artist).map(String::from) {
            let line = std::mem::replace(&mut song.artist, name);
            song.other.entry(music::BYLINE).or_insert(line.into());
        }
    }
    // Their photos were kept under those lines too
    if let Some(Value::Object(photos)) = saved.choices.other.get_mut("artistMetadata") {
        let found: Vec<(String, Value)> = photos.iter().filter(|(_, about)| about["artwork"].as_str().is_some_and(|photo| !photo.is_empty()))
            .filter_map(|(line, about)| Some((music::artist_in(line)?.to_string(), about.clone()))).collect();
        for (name, about) in found {
            photos.entry(name).or_insert(about);
        }
    }
    library
}

impl Store {
    pub fn open(folder: &Path) -> Result<Store, String> {
        std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
        keep_first(folder).map_err(|e| format!("Could not put a copy of the library aside: {e}"))?;
        let library = if folder.join("library.json").exists() || folder.join("library.json.bak").exists() { with_artists(open(folder)?) } else { empty() };
        Ok(Store { folder: folder.into(), library: Mutex::new(library), unsaved: AtomicBool::new(false), version: AtomicU64::new(0), writing: Mutex::default(), trouble: Mutex::default(), failing: AtomicBool::new(false), files_unsaved: AtomicBool::new(false) })
    }

    fn library(&self) -> MutexGuard<'_, Opened> {
        self.library.lock().unwrap_or_else(|broken| broken.into_inner())
    }

    /// Everything the screens show, except the queue
    pub fn whole(&self) -> Result<Value, String> {
        let library = self.library();
        let saved = &library.saved;
        Ok(json!({ "library": saved.library.songs, "favourites": saved.favourites.songs, "playlists": saved.playlists, "searchHistory": saved.search_history,
            "settings": saved.settings, "choices": saved.choices, "files": library.files }))
    }

    pub fn played(&self) -> (Vec<Song>, usize, Playing, BTreeMap<String, f64>) {
        let saved = &self.library().saved;
        (saved.queue.songs.clone(), saved.index.max(0) as usize, saved.settings.clone(), saved.choices.positions.clone())
    }

    /// The song with everything that is known about it: the screens hold less
    pub fn full(&self, song: Song) -> Song {
        let library = self.library();
        let saved = &library.saved;
        let found = saved.library.songs.iter().chain(&saved.favourites.songs).find(|known| known.id == song.id).cloned();
        found.unwrap_or(song)
    }

    pub fn path(&self, id: &str) -> Option<PathBuf> {
        // Every chapter of an audiobook is in the same file
        let library = self.library();
        library.path(id).or_else(|| library.path(id.split_once(":chapter:")?.0))
    }

    pub fn version(&self) -> u64 {
        self.version.load(SeqCst)
    }

    /// A download whose file is gone, as in a library that came from another app, can be downloaded again
    pub fn is_downloaded(&self, id: &str) -> bool {
        self.download_of(id).is_some()
    }

    /// The file of a song from YouTube that was downloaded
    pub fn download_of(&self, id: &str) -> Option<PathBuf> {
        let library = self.library();
        let song = library.saved.library.songs.iter().find(|song| song.downloaded && song.source_id == id)?;
        library.path(&song.id).filter(|path| path.exists())
    }

    /// Songs of the library, in its order
    pub fn some(&self, ids: &[String]) -> Vec<Song> {
        let wanted: HashSet<&String> = ids.iter().collect();
        self.library().saved.library.songs.iter().filter(|song| wanted.contains(&song.id)).cloned().collect()
    }

    /// Imported songs, and where their files are
    pub fn add(&self, songs: Vec<Song>, files: BTreeMap<String, String>) {
        let library = &mut *self.library();
        library.files.extend(files);
        library.saved.library.songs.extend(songs);
        self.lists_changed(library);
    }

    /// Adds songs, or puts them in place of those with the same id, wherever they are. What only the
    /// library knows about a song stays. Gives the songs as they are now.
    pub fn merge(&self, songs: &[Song], files: BTreeMap<String, String>) -> Vec<Song> {
        let library = &mut *self.library();
        library.files.extend(files);
        let saved = &mut library.saved;
        let mut merged = Vec::new();
        let mut known: HashMap<String, usize> = saved.library.songs.iter().enumerate().map(|(at, song)| (song.id.clone(), at)).collect();
        for song in songs {
            let mut song = song.clone();
            if let Some(at) = known.get(&song.id) {
                let old = &mut saved.library.songs[*at];
                (song.added, song.downloaded) = (old.added, old.downloaded);
                for (new, old) in [(&mut song.source_id, &old.source_id), (&mut song.artist_id, &old.artist_id), (&mut song.source_artwork, &old.source_artwork)] {
                    if new.is_empty() {
                        *new = old.clone();
                    }
                }
                // A song without a cover of its own can have one from YouTube
                if song.artwork.is_empty() {
                    song.artwork = song.source_artwork.clone();
                }
                for (name, value) in &old.other {
                    song.other.entry(name.clone()).or_insert(value.clone());
                }
                *old = song.clone();
            } else {
                known.insert(song.id.clone(), saved.library.songs.len());
                saved.library.songs.push(song.clone());
            }
            merged.push(song);
        }
        let new: HashMap<&str, &Song> = merged.iter().map(|song| (song.id.as_str(), song)).collect();
        for list in saved.playlists.iter_mut().map(|list| &mut list.tracks).chain([&mut saved.favourites]) {
            for song in &mut list.songs {
                if let Some(new) = new.get(song.id.as_str()) {
                    *song = (*new).clone();
                }
            }
        }
        for song in merged.iter().filter(|song| song.downloaded && !song.source_id.is_empty()) {
            library.downloads.insert(song.source_id.clone(), song.clone());
        }
        self.lists_changed(library);
        merged
    }

    /// The id that a file has in the library. The chapters of a book share it.
    pub fn id_of(&self, path: &Path) -> Option<String> {
        let library = self.library();
        let (id, _) = library.files.iter().find(|(_, place)| Path::new(place) == path)?;
        Some(id.split(":chapter:").next().unwrap_or(id).into())
    }

    /// The songs that come from the file with this id
    pub fn ids_in(&self, id: &str) -> Vec<String> {
        let library = self.library();
        library.saved.library.songs.iter().map(|song| &song.id).filter(|known| known.split(":chapter:").next() == Some(id)).cloned().collect()
    }

    pub fn own_files(&self) -> Vec<(Song, PathBuf)> {
        let library = self.library();
        library.saved.library.songs.iter().filter(|song| song.kind == Kind::Local).filter_map(|song| Some((song.clone(), library.path(&song.id)?))).collect()
    }

    pub fn files_moved(&self, moved: &[(PathBuf, PathBuf)]) {
        let library = &mut *self.library();
        for place in library.files.values_mut() {
            if let Some((_, to)) = moved.iter().find(|(from, _)| from == Path::new(place)) {
                *place = to.to_string_lossy().into_owned();
            }
        }
        self.lists_changed(library);
    }

    pub fn remove(&self, ids: &HashSet<String>, instead: Option<&str>) {
        let library = &mut *self.library();
        let saved = &mut library.saved;
        let instead = saved.library.songs.iter().find(|song| Some(song.id.as_str()) == instead).cloned();
        saved.library.songs.retain(|song| !ids.contains(&song.id));
        for list in saved.playlists.iter_mut().map(|list| &mut list.tracks).chain([&mut saved.favourites]) {
            let mut there = HashSet::new();
            list.songs = std::mem::take(&mut list.songs).into_iter()
                .filter_map(|song| if ids.contains(&song.id) { instead.clone() } else { Some(song) })
                // The one that stays can be in the list already
                .filter(|song| instead.as_ref().is_none_or(|instead| instead.id != song.id) || there.insert(song.id.clone())).collect();
        }
        library.files.retain(|id, _| !ids.contains(id));
        library.downloads.retain(|_, song| !ids.contains(&song.id));
        self.lists_changed(library);
    }

    pub fn choice(&self, name: &str) -> Value {
        self.library().saved.choices.other.get(name).cloned().unwrap_or_default()
    }

    pub fn output(&self) -> String {
        self.library().saved.choices.output_id.clone()
    }
    pub fn set_output(&self, id: &str) {
        self.library().saved.choices.output_id = id.into();
    }
    pub fn cache_mb(&self) -> u32 {
        self.library().saved.choices.cache_mb as u32
    }

    pub fn add_download(&self, song: Song, path: PathBuf) {
        let library = &mut *self.library();
        let lost: Vec<String> = library.saved.library.songs.iter().filter(|old| old.downloaded && old.source_id == song.source_id).map(|old| old.id.clone()).collect();
        for id in lost {
            // Its place in favourites and playlists goes to the new one
            library.files.remove(&id);
            library.saved.library.songs.retain(|old| old.id != id);
            let saved = &mut library.saved;
            for list in saved.playlists.iter_mut().map(|list| &mut list.tracks).chain([&mut saved.favourites]) {
                list.songs.iter_mut().filter(|old| old.id == id).for_each(|old| *old = song.clone());
            }
        }
        library.files.insert(song.id.clone(), path.to_string_lossy().into_owned());
        library.downloads.insert(song.source_id.clone(), song.clone());
        library.saved.library.songs.push(song);
        self.lists_changed(library);
    }

    /// Removes a download's file and takes it out of every list
    pub fn delete_download(&self, id: &str, audio: &Path) -> Result<(), String> {
        let library = &mut *self.library();
        let song = library.saved.library.songs.iter().find(|song| song.id == id).cloned().ok_or("This song is not in the library any more.")?;
        timbre_downloads::delete(&song, &library.files, audio)?;
        timbre_downloads::forget(&mut library.saved, id);
        library.files.remove(id);
        library.downloads.remove(&song.source_id);
        self.lists_changed(library);
        Ok(())
    }

    /// Where the files are is worth more than a moment: without it a song can't be found again
    fn lists_changed(&self, library: &Opened) {
        self.version.fetch_add(1, SeqCst);
        self.changed();
        // The library itself follows within two seconds. What fails here is tried again then, and mentioned.
        self.files_unsaved.store(self.write_files(library).is_err(), SeqCst);
    }

    /// Only with the library held, so no older list is written over a newer one
    fn write_files(&self, library: &Opened) -> Result<(), String> {
        for (name, value) in [("files.json", json!(library.files)), ("downloads.json", json!(library.downloads))] {
            put(&self.folder.join(name), value.to_string().as_bytes()).map_err(|e| e.to_string())?;
        }
        self.files_unsaved.store(false, SeqCst);
        Ok(())
    }

    pub fn local_music(&self, but: &Song) -> Vec<Song> {
        self.library().saved.library.songs.iter().filter(|song| song.kind == Kind::Local && !song.book && song.id != but.id && song.source_id != but.id).cloned().collect()
    }

    pub fn plays(&self, id: &str) -> f64 {
        self.library().saved.choices.play_counts.get(id).copied().unwrap_or(0.0)
    }
    pub fn count(&self, id: &str) {
        *self.library().saved.choices.play_counts.entry(id.into()).or_default() += 1.0;
        self.changed();
    }
    pub fn keep_position(&self, id: &str, position: Option<f64>) {
        let positions = &mut self.library().saved.choices.positions;
        match position {
            Some(position) => drop(positions.insert(id.into(), position)),
            None => drop(positions.remove(id)),
        }
        self.changed();
    }

    pub fn save(&self, changes: Changes) {
        let mut library = self.library();
        let saved = &mut library.saved;
        if changes.favourites.is_some() || changes.playlists.is_some() {
            let known = known(saved);
            if let Some(songs) = changes.favourites {
                replace(&mut saved.favourites, songs, &known);
            }
            if let Some(lists) = changes.playlists {
                let mut before = std::mem::take(&mut saved.playlists);
                for new in lists {
                    let mut list = before.iter().position(|old| old.id == new.id).map(|at| before.remove(at)).unwrap_or(Playlist { id: new.id, ..Playlist::default() });
                    list.name = new.name;
                    replace(&mut list.tracks, new.tracks.songs, &known);
                    saved.playlists.push(list);
                }
            }
        }
        let choices = &mut saved.choices;
        saved.search_history = changes.search_history.unwrap_or(std::mem::take(&mut saved.search_history));
        saved.settings.volume = changes.volume.unwrap_or(saved.settings.volume);
        choices.theme = changes.theme.unwrap_or(std::mem::take(&mut choices.theme));
        choices.css_live = changes.css_live.unwrap_or(std::mem::take(&mut choices.css_live));
        for (name, value) in [("navModel", changes.nav_model.map(Value::from)), ("discordHideBooks", changes.discord_hide_books.map(Value::from))] {
            if let Some(value) = value {
                choices.other.insert(name.into(), value);
            }
        }
        choices.cache_mb = changes.cache_mb.unwrap_or(choices.cache_mb);
        if let Some(new) = changes.artist_metadata {
            let known = choices.other.entry("artistMetadata").or_insert_with(|| json!({}));
            if !known.is_object() {
                *known = json!({});
            }
            for (name, about) in new {
                match (&mut known[&name], about) {
                    (Value::Object(old), Value::Object(new)) => old.extend(new),
                    (old, new) => *old = new,
                }
            }
        }
    }

    /// Something has to be written down soon
    pub fn changed(&self) {
        self.unsaved.store(true, SeqCst);
    }

    /// Writes the library a moment after it changed, and at most every two seconds
    pub fn run(self: Arc<Self>, player: Arc<Player>) {
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_secs(2));
            if self.unsaved.load(SeqCst) {
                self.write(&player);
            }
        });
    }

    pub fn write(&self, player: &Player) {
        let _one = self.writing.lock().unwrap_or_else(|broken| broken.into_inner());
        self.unsaved.store(false, SeqCst);
        let ((_, queue, at), (shuffle, repeat, autoplay)) = (player.queue(), player.choices());
        let text = {
            let saved = &mut self.library().saved;
            saved.queue.songs = queue.iter().map(|song| (**song).clone()).collect();
            saved.index = if queue.is_empty() { -1 } else { at as i64 };
            (saved.settings.shuffle, saved.settings.repeat, saved.settings.autoplay) = (shuffle, repeat, autoplay);
            serde_json::to_vec(saved)
        };
        let mut done = text.map_err(|e| e.to_string()).and_then(|text| put(&self.folder.join("library.json"), &text).map_err(|e| e.to_string()));
        if self.files_unsaved.load(SeqCst) {
            done = done.and(self.write_files(&self.library()));
        }
        if let Err(why) = &done {
            self.changed();
            // It is tried again every two seconds, but said once
            if !self.failing.load(SeqCst) {
                *self.trouble.lock().unwrap() = Some(format!("Your library could not be saved: {why}"));
            }
        }
        self.failing.store(done.is_err(), SeqCst);
    }

    /// What the user has to know, once
    pub fn trouble(&self) -> Option<String> {
        self.trouble.lock().unwrap().take()
    }

    /// Writes the three lists, without the music, into a ZIP file as today's app does
    pub fn copy(&self, out: impl Write) -> std::io::Result<()> {
        let _one = self.writing.lock().unwrap_or_else(|broken| broken.into_inner());
        let mut zip = Zip::new(out);
        for name in ["library.json", "files.json", "downloads.json"] {
            // A list that was never written has no file, but a library always has one
            let bytes = match std::fs::read(self.folder.join(name)) {
                Err(why) if why.kind() == std::io::ErrorKind::NotFound && name != "library.json" => continue,
                bytes => bytes?,
            };
            let mut sum = Sum::default();
            sum.add(&bytes);
            zip.add(name.into(), bytes.len() as u64, sum.get(), &mut &bytes[..])?;
        }
        zip.finish()?.flush()
    }

    /// Replaces this library with the one in `folder`, or leaves everything as it was. The old one stays
    /// beside it as `before-….json`. `then` makes the player follow, before anything is written again.
    pub fn take_over(&self, folder: &Path, then: impl FnOnce()) -> Result<String, String> {
        let new = with_artists(open(folder)?);
        let report = new.to_string().lines().map(String::from).chain(new.problems()).collect::<Vec<_>>().join("\n");
        let _one = self.writing.lock().unwrap_or_else(|broken| broken.into_inner());
        let mut library = self.library();
        let lists = [("library.json", json!(new.saved)), ("files.json", json!(new.files)), ("downloads.json", json!(new.downloads))];
        let place = |start: &str, name: &str, end: &str| self.folder.join(format!("{start}{name}{end}"));
        for (name, value) in &lists {
            let (own, aside, before) = (place("", name, ""), place("", name, ".bak"), place("before-", name, ""));
            let counts = if aside.exists() { aside } else { own };
            if counts.exists() {
                std::fs::copy(counts, before).map_err(|e| e.to_string())?;
            } else if before.exists() {
                std::fs::remove_file(before).map_err(|e| e.to_string())?;
            }
            put(&place("taken-", name, ""), value.to_string().as_bytes()).map_err(|e| e.to_string())?;
        }
        let swap = || lists.iter().try_for_each(|(name, _)| {
            std::fs::rename(place("taken-", name, ""), place("", name, ""))?;
            without(&place("", name, ".bak"))
        });
        if let Err(why) = swap() {
            for (name, _) in &lists {
                let (own, before) = (place("", name, ""), place("before-", name, ""));
                let _ = if before.exists() { std::fs::copy(before, own).map(drop) } else { without(&own) };
            }
            return Err(why.to_string());
        }
        *library = new;
        drop(library);
        self.files_unsaved.store(false, SeqCst);
        self.version.fetch_add(1, SeqCst);
        then();
        Ok(report)
    }
}

/// Copies the library as today's Timbre left it, before this app writes to it for the first time
fn keep_first(folder: &Path) -> std::io::Result<()> {
    let (kept, new) = (folder.join("before-rust"), folder.join("before-rust.new"));
    let there: Vec<_> = ["library.json", "files.json", "downloads.json"].into_iter().flat_map(|name| [name.to_string(), format!("{name}.bak")]).filter(|name| folder.join(name).exists()).collect();
    if kept.exists() || there.is_empty() {
        return Ok(());
    }
    std::fs::create_dir_all(&new)?;
    for name in there {
        std::fs::copy(folder.join(&name), new.join(&name))?;
    }
    std::fs::rename(new, kept)
}

/// Writes the whole file beside the old one first, so a crash halfway leaves the old one
fn put(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let new = path.with_extension("json.new");
    let mut file = std::fs::File::create(&new)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    std::fs::rename(&new, path)?;
    // Set aside by older Androids during a write that never ended. It would count before this one.
    without(&path.with_extension("json.bak"))
}

/// Removes a file, if it is there
fn without(path: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}
