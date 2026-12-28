//! Music that stays where the user has it, on a computer: Timbre only remembers the place of each file.
//! What is written over a file, moved or thrown away is up to the app around the core.

use crate::{Core, Result};
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use timbre_files::About;
use timbre_library::Song;

#[derive(Debug, Default, PartialEq)]
pub struct Added {
    pub songs: Vec<Song>,
    /// Files that could not be read
    pub lost: usize,
}

/// Where a song that is downloaded goes, when the user decides that
pub struct Elsewhere {
    /// Gets a name for the file and gives the place, or none if the user changed their mind. It may take its time.
    pub choose: Box<dyn FnOnce(String) -> Option<PathBuf> + Send>,
    /// Does what remains to be done with the file in its place, such as writing tags
    pub finish: Box<dyn FnOnce(&Song, &Path) + Send>,
}

pub(crate) fn now() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as f64
}

/// The songs in a file, or the chapters of a book. `covers` is put before the id to load the cover.
/// What the file doesn't say stays as it was in `old`.
pub(crate) fn read(path: &Path, id: &str, book: bool, covers: &str, old: Option<&Song>) -> Result<Vec<Song>> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    if !timbre_files::is_audio(&name) {
        return Err(format!("{name} is not an audio file that Timbre can play."));
    }
    let info = timbre_files::read(File::open(path).map_err(|why| format!("Cannot open {name}: {why}"))?, &name)?;
    let artwork = if info.cover.is_some() { format!("{covers}{id}") } else { String::new() };
    let mut songs = timbre_files::songs(&info, &About { id, file_name: &name, book, artwork: &artwork, added: now() });
    if let (Some(old), [song]) = (old, &mut songs[..]) {
        for (said, new, old) in [(&info.title, &mut song.title, &old.title), (&info.artist, &mut song.artist, &old.artist), (&info.album, &mut song.album, &old.album)] {
            if said.is_empty() && !old.is_empty() {
                *new = old.clone();
            }
        }
    }
    Ok(songs)
}

/// A file that may be on another disk
pub(crate) fn move_file(from: &Path, to: &Path) -> std::io::Result<()> {
    if fs::rename(from, to).is_ok() {
        return Ok(());
    }
    let beside = to.with_file_name(format!(".timbre-{}", now()));
    let copied = fs::copy(from, &beside).and_then(|_| fs::rename(&beside, to));
    if copied.is_err() {
        let _ = fs::remove_file(&beside);
    }
    copied.and_then(|()| fs::remove_file(from))
}

impl Core {
    /// Adds files that the user chose, without copying them, and reads those again that are in the library.
    /// `go_on` is asked before each file with its number, and ends the work with a no.
    pub fn add_files(&self, paths: &[PathBuf], book: bool, covers: &str, go_on: impl FnMut(usize) -> bool) -> Result<Added> {
        self.add(paths, book, covers, true, go_on)
    }

    /// The same for a song whose tags Timbre itself wrote: what the file doesn't say, the user took away
    pub fn add_written(&self, path: PathBuf, covers: &str) -> Result<Added> {
        self.add(&[path], false, covers, false, |_| true)
    }

    fn add(&self, paths: &[PathBuf], book: bool, covers: &str, keep: bool, mut go_on: impl FnMut(usize) -> bool) -> Result<Added> {
        let mut added = Added::default();
        let mut gone = HashSet::new();
        let mut files = BTreeMap::new();
        for (at, path) in paths.iter().enumerate() {
            if !go_on(at) {
                break;
            }
            let known = self.store.id_of(path);
            let id = match &known {
                Some(known) => known.clone(),
                None => timbre_files::new_id().map_err(|why| why.to_string())?,
            };
            let old = self.song(&id).filter(|_| keep);
            // A name that is no text can't be written into the library
            let (Some(place), Ok(songs)) = (path.to_str(), read(path, &id, book, covers, old.as_ref())) else {
                added.lost += 1;
                continue;
            };
            if known.is_some() {
                // A book that has fewer chapters now, or a song that is a book now
                gone.extend(self.store.ids_in(&id).into_iter().filter(|old| songs.iter().all(|song| song.id != *old)));
            }
            files.insert(id, place.to_string());
            files.extend(songs.iter().map(|song| (song.id.clone(), place.to_string())));
            added.songs.extend(songs);
        }
        if !gone.is_empty() {
            self.remove_songs(&gone, None);
        }
        self.merge(&added.songs, files);
        Ok(added)
    }

    /// New songs, and those that changed. These keep their place in every list.
    pub fn merge(&self, songs: &[Song], files: BTreeMap<String, String>) {
        let merged = self.store.merge(songs, files);
        self.player.renew(&merged);
    }

    /// Every song of the library that is a file, with its place
    pub fn own_files(&self) -> Vec<(Song, PathBuf)> {
        self.store.own_files()
    }

    /// The song with everything that is known about it
    pub fn song(&self, id: &str) -> Option<Song> {
        self.store.some(&[id.to_string()]).pop()
    }

    /// The user gave files another name or folder
    pub fn files_moved(&self, moved: &[(PathBuf, PathBuf)]) {
        self.store.files_moved(moved);
    }

    /// Takes songs out of the library and every list. With `instead`, playlists and favourites get that song.
    pub fn remove_songs(&self, ids: &HashSet<String>, instead: Option<&str>) {
        self.store.remove(ids, instead);
        for id in ids {
            self.player.forget(id);
        }
    }

    /// Saves a song from YouTube where the user wants it
    pub fn download_to(&self, song: Song, elsewhere: Elsewhere, covers: &str) {
        self.downloading.begin(self.runtime.handle(), song, Some((elsewhere, covers.into())));
    }
}
