//! Copies the files the user chose into the app's own folder and reads them.

use crate::{now, read, songs, About};
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use timbre_library::{Kind, Song};

pub const FORMATS: [&str; 10] = ["mp3", "m4a", "m4b", "mp4", "flac", "ogg", "opus", "wav", "aac", "webm"];
/// In one import
pub const MOST_FILES: usize = 2000;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Imported {
    pub songs: Vec<Song>,
    /// Where the audio of each song is, as in `files.json`
    pub files: BTreeMap<String, String>,
}

pub fn is_audio(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(_, ending)| FORMATS.iter().any(|format| ending.eq_ignore_ascii_case(format)))
}

/// All audio files in a folder and the folders in it, in order of their names
pub fn audio_files(folder: &Path) -> Result<Vec<PathBuf>, String> {
    fn walk(folder: &Path, depth: usize, found: &mut Vec<PathBuf>) -> Result<(), String> {
        let cannot = |error: io::Error| format!("Cannot open {}: {error}", folder.display());
        let mut entries = fs::read_dir(folder).map_err(cannot)?.collect::<Result<Vec<_>, _>>().map_err(cannot)?;
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            // A link is not followed: it could lead round in a circle
            let kind = entry.file_type().map_err(cannot)?;
            if kind.is_dir() {
                if depth == 32 {
                    return Err("Folder is too large".into());
                }
                walk(&entry.path(), depth + 1, found)?;
            } else if kind.is_file() && is_audio(&entry.file_name().to_string_lossy()) {
                if found.len() == 10_000 {
                    return Err("Folder is too large".into());
                }
                found.push(entry.path());
            }
        }
        Ok(())
    }
    let mut found = Vec::new();
    walk(folder, 0, &mut found)?;
    Ok(found)
}

/// Copies one file into `audio`, and its cover into `covers`. `name` is what the user sees, with its
/// ending. `cover_address` is put before the name of the cover to load it, such as "covers/".
/// Leaves nothing behind when it fails.
pub fn import(mut from: impl Read, name: &str, book: bool, audio: &Path, covers: &Path, cover_address: &str) -> Result<Imported, String> {
    if !is_audio(name) {
        return Err(format!("{name} is not an audio file that Timbre can play."));
    }
    let failed = |error: io::Error| format!("Cannot save {name}: {error}");
    fs::create_dir_all(audio).and_then(|_| fs::create_dir_all(covers)).map_err(failed)?;
    let unique = uuid().map_err(failed)?;
    let ending = name.rsplit_once('.').map_or("", |(_, ending)| ending);
    let path = audio.join(format!("{unique}.{ending}"));
    let mut left_behind = Unfinished(vec![path.clone()]);
    let mut file = File::options().read(true).write(true).create_new(true).open(&path).map_err(failed)?;
    io::copy(&mut from, &mut file).map_err(failed)?;
    file.sync_all().map_err(failed)?;

    let mut info = read(file, name)?;
    let mut artwork = String::new();
    // A cover that can't be saved doesn't cost the song
    if let Some(cover) = info.cover.take() {
        let file = format!("{unique}.{}", cover.ending);
        left_behind.0.push(covers.join(&file));
        if fs::write(covers.join(&file), cover.bytes).is_ok() {
            artwork = format!("{cover_address}{file}");
        }
    }
    let id = format!("local:{unique}");
    let songs = songs(&info, &About { id: &id, file_name: name, book, artwork: &artwork, added: now() });
    let place = path.to_str().ok_or("the folder has a name that is no text")?.to_owned();
    let ids = std::iter::once(id.clone()).chain(songs.iter().map(|song| song.id.clone()));
    let files = ids.map(|id| (id, place.clone())).collect();
    left_behind.0.clear();
    Ok(Imported { songs, files })
}

/// Files that are removed again, unless everything went well
struct Unfinished(Vec<PathBuf>);

impl Drop for Unfinished {
    fn drop(&mut self) {
        for path in &self.0 {
            let _ = fs::remove_file(path);
        }
    }
}

/// For a new song on this device
pub fn new_id() -> io::Result<String> {
    Ok(format!("local:{}", uuid()?))
}

/// A random name, as Java's `UUID.randomUUID()` gives
fn uuid() -> io::Result<String> {
    let mut bytes = [0; 16];
    File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    bytes[6] = bytes[6] & 0x0f | 0x40;
    bytes[8] = bytes[8] & 0x3f | 0x80;
    let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    Ok(format!("{}-{}-{}-{}-{}", &hex[..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..]))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Usage {
    pub bytes: u64,
    pub tracks: usize,
    /// Of these, the size isn't known
    pub unknown: usize,
}

/// How much space the user's music takes, without audiobooks. Songs in one file count once.
/// `size_of` asks Android for the size of a file that isn't the app's own.
pub fn usage<'a>(songs: impl IntoIterator<Item = &'a Song>, files: &BTreeMap<String, String>, size_of: impl Fn(&str) -> Option<u64>) -> Usage {
    let (mut usage, mut seen) = (Usage::default(), HashSet::new());
    for song in songs.into_iter().filter(|song| song.kind == Kind::Local && !song.book) {
        let Some(place) = files.get(&song.id) else { continue };
        let size = if place.starts_with("content://") {
            size_of(place)
        } else {
            match fs::metadata(place) {
                Ok(file) if file.is_file() => Some(file.len()),
                _ => continue,
            }
        };
        if seen.insert(place) {
            usage.tracks += 1;
            usage.bytes += size.unwrap_or(0);
            usage.unknown += size.is_none() as usize;
        }
    }
    usage
}
