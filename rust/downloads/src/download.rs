//! Songs the user downloads. They become local songs that remember where they came from.

use crate::cache::Cache;
use crate::fetch::{check_id, clean, fetch, Online, Partial};
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use timbre_files::About;
use timbre_library::{Saved, Song, Songs};

const AT_ONCE: usize = 2;

#[derive(Clone, Debug, PartialEq)]
pub struct Downloaded {
    /// For the library, and for `downloads.json` under its `source_id`
    pub song: Song,
    /// For `files.json` under the song's id
    pub path: PathBuf,
}

pub struct Downloads {
    folder: PathBuf,
    working: Mutex<HashSet<String>>,
}

impl Downloads {
    /// `folder` is where imported files are too.
    pub fn open(folder: impl Into<PathBuf>) -> Result<Downloads, String> {
        let folder = folder.into();
        clean(&folder)?;
        Ok(Downloads { folder, working: Mutex::default() })
    }

    /// Downloads a song from YouTube, or copies it if it is in the cache. Look for it with
    /// [`existing`] first: a song is never saved twice. `added` is in milliseconds since 1970.
    pub async fn download<O: Online>(&self, online: &O, cache: &Cache, song: &Song, added: f64, progress: impl Fn(u64, u64)) -> Result<Downloaded, String> {
        let id = song.id.as_str();
        check_id(id)?;
        let _working = Working::begin(&self.working, id)?;
        let partial = Partial::beside(&self.folder.join(format!("download-{id}")));
        let read = || {
            let ending = if is_webm(partial.path()) { "webm" } else { "m4a" };
            let name = format!("download-{id}.{ending}");
            let file = File::open(partial.path()).map_err(|e| format!("Could not save downloaded audio: {e}"))?;
            Ok::<_, String>((timbre_files::read(file, &name)?, name))
        };
        let copied = cache.get(id).is_some_and(|cached| fs::copy(cached, partial.path()).is_ok_and(|size| size > 0));
        let cached = if copied { read().ok() } else { None };
        let (info, name) = match cached {
            Some(found) => found,
            None => {
                if copied {
                    cache.remove(id);
                }
                fetch(online, id, &partial, u64::MAX, progress).await?;
                read()?
            }
        };

        let local = timbre_files::new_id().map_err(|e| e.to_string())?;
        let about = About { id: &local, file_name: &name, artwork: &song.artwork, added, book: false };
        let mut saved = timbre_files::songs(&info, &about).swap_remove(0);
        // YouTube's files say nothing about the song
        saved.title = song.title.clone();
        saved.artist = song.artist.clone();
        saved.artist_id = song.artist_id.clone();
        if !song.album.trim().is_empty() {
            saved.album = song.album.clone();
        }
        saved.downloaded = true;
        saved.source_id = id.into();
        saved.source_artwork = song.artwork.clone();
        let path = self.folder.join(name);
        partial.keep_as(&path)?;
        Ok(Downloaded { song: saved, path })
    }
}

struct Working<'a> {
    all: &'a Mutex<HashSet<String>>,
    id: &'a str,
}

impl<'a> Working<'a> {
    fn begin(all: &'a Mutex<HashSet<String>>, id: &'a str) -> Result<Working<'a>, String> {
        let mut ids = all.lock().unwrap_or_else(PoisonError::into_inner);
        if ids.len() >= AT_ONCE || !ids.insert(id.into()) {
            return Err("Wait for the current downloads to finish.".into());
        }
        Ok(Working { all, id })
    }
}

impl Drop for Working<'_> {
    fn drop(&mut self) {
        self.all.lock().unwrap_or_else(PoisonError::into_inner).remove(self.id);
    }
}

fn is_webm(path: &Path) -> bool {
    let mut head = [0; 4];
    File::open(path).and_then(|mut file| file.read_exact(&mut head)).is_ok() && head == [0x1a, 0x45, 0xdf, 0xa3]
}

/// The download of a song from YouTube, if there is one and its file is still there. Give it the
/// entries of `downloads.json` and of the library.
pub fn existing<'a>(id: &str, songs: impl IntoIterator<Item = &'a Song>, files: &BTreeMap<String, String>) -> Option<&'a Song> {
    songs.into_iter().find(|song| song.downloaded && song.source_id == id && files.get(&song.id).is_some_and(|place| Path::new(place).is_file()))
}

/// Deletes the file of a download, and nothing else: only a file in the app's own folder. Afterwards
/// take it out of `files.json` and `downloads.json`, and out of the library with [`forget`].
pub fn delete(song: &Song, files: &BTreeMap<String, String>, folder: &Path) -> Result<(), String> {
    if !song.downloaded {
        return Err("Only songs downloaded by Timbre can be deleted.".into());
    }
    let place = Path::new(files.get(&song.id).ok_or("Download is no longer available.")?);
    let folder = folder.canonicalize().map_err(|_| "Could not delete this download. Try again.")?;
    // The file itself can be gone already
    let parent = place.parent().and_then(|parent| parent.canonicalize().ok());
    if parent.as_ref() != Some(&folder) || place.file_name().is_none() {
        return Err("This file is not a Timbre download.".into());
    }
    match fs::symlink_metadata(place) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Ok(about) if about.is_file() => fs::remove_file(place).map_err(|_| "Could not delete this download. Try again.".into()),
        _ => Err("This file is not a Timbre download.".into()),
    }
}

/// Takes a song out of every list. The queue stays at the song that plays.
pub fn forget(saved: &mut Saved, id: &str) {
    let playing = usize::try_from(saved.index).unwrap_or(0).min(saved.queue.songs.len());
    let before = saved.queue.songs[..playing].iter().filter(|song| song.id == id).count() as i64;
    let remove = |list: &mut Songs| list.songs.retain(|song| song.id != id);
    remove(&mut saved.queue);
    saved.index = (saved.index - before).min(saved.queue.songs.len() as i64 - 1);
    remove(&mut saved.library);
    remove(&mut saved.favourites);
    saved.playlists.iter_mut().for_each(|playlist| remove(&mut playlist.tracks));
}
