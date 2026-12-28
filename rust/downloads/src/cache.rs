//! Copies of songs that were played or come next. The ones not used for longest make room.

use crate::fetch::{check_id, clean, fetch, Online, Partial};
use std::collections::HashSet;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::task::{Poll, Waker};
use std::time::SystemTime;

pub const LEAST_MB: u32 = 128;
pub const USUAL_MB: u32 = 512;
pub const MOST_MB: u32 = 4096;
/// The song that plays and the one after it
const AT_ONCE: usize = 2;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Status {
    pub bytes: u64,
    pub tracks: usize,
    /// In bytes
    pub limit: u64,
    /// Songs being fetched now
    pub working: usize,
}

pub struct Cache {
    folder: PathBuf,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    limit: u64,
    protected: Vec<String>,
    working: HashSet<String>,
    /// Who to wake when a song is no longer on its way
    waiting: Vec<Waker>,
    /// Goes up when the user empties the cache, so that songs still on their way don't come back
    emptied: u64,
}

struct Entry {
    path: PathBuf,
    size: u64,
    used: SystemTime,
}

fn in_bytes(mb: u32) -> u64 {
    mb.clamp(LEAST_MB, MOST_MB) as u64 * 1_048_576
}

impl Cache {
    pub fn open(folder: impl Into<PathBuf>, limit_mb: u32) -> Result<Cache, String> {
        let folder = folder.into();
        clean(&folder)?;
        let cache = Cache { folder, state: Mutex::new(State { limit: in_bytes(limit_mb), ..State::default() }) };
        cache.make_room();
        Ok(cache)
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn place(&self, id: &str) -> PathBuf {
        self.folder.join(format!("{id}.audio"))
    }

    /// The copy of a song, which now counts as just used
    pub fn get(&self, id: &str) -> Option<PathBuf> {
        check_id(id).ok()?;
        let path = self.place(id);
        let file = File::open(&path).ok().filter(|file| file.metadata().is_ok_and(|about| about.is_file()))?;
        let _ = file.set_modified(SystemTime::now());
        Some(path)
    }

    /// Fetches a copy, unless there is one already. If the song is on its way, waits for that copy.
    /// Fails if two others are on their way.
    pub async fn keep<O: Online>(&self, online: &O, id: &str) -> Result<PathBuf, String> {
        check_id(id)?;
        let (_working, limit, emptied) = loop {
            std::future::poll_fn(|context| {
                let mut state = self.state();
                if !state.working.contains(id) {
                    return Poll::Ready(());
                }
                state.waiting.push(context.waker().clone());
                Poll::Pending
            })
            .await;
            if let Some(path) = self.get(id) {
                return Ok(path);
            }
            let mut state = self.state();
            if state.working.contains(id) {
                // Another one who waited was faster
                continue;
            }
            if state.working.len() >= AT_ONCE {
                return Err("Other songs are still being fetched.".into());
            }
            state.working.insert(id.into());
            break (Working { cache: self, id }, state.limit, state.emptied);
        };
        let path = self.place(id);
        let partial = Partial::beside(&path);
        fetch(online, id, &partial, limit, |_, _| {}).await?;
        {
            let state = self.state();
            if state.emptied != emptied {
                return Err("The offline cache was emptied.".into());
            }
            partial.keep_as(&path)?;
        }
        self.make_room();
        // The limit may have been lowered meanwhile
        self.get(id).ok_or_else(|| "Track exceeds offline cache limit".into())
    }

    /// Removes a copy that turned out to be damaged
    pub fn remove(&self, id: &str) {
        if check_id(id).is_ok() {
            let _ = fs::remove_file(self.place(id));
        }
    }

    /// The songs that must not make room, such as the one that plays and the next one
    pub fn protect(&self, ids: &[&str]) {
        self.state().protected = ids.iter().map(|id| (*id).to_owned()).collect();
    }

    pub fn status(&self) -> Status {
        let entries = self.entries();
        let state = self.state();
        Status { bytes: entries.iter().map(|entry| entry.size).sum(), tracks: entries.len(), limit: state.limit, working: state.working.len() }
    }

    pub fn set_limit(&self, mb: u32) -> Status {
        self.state().limit = in_bytes(mb);
        self.make_room();
        self.status()
    }

    /// Removes all copies, also of the song that plays. Songs on their way are not kept either.
    pub fn clear(&self) -> Status {
        {
            let mut state = self.state();
            state.emptied += 1;
            for entry in self.entries() {
                let _ = fs::remove_file(entry.path);
            }
        }
        self.status()
    }

    fn entries(&self) -> Vec<Entry> {
        let read = |path: PathBuf| {
            let about = fs::metadata(&path).ok().filter(|about| about.is_file())?;
            Some(Entry { size: about.len(), used: about.modified().ok()?, path })
        };
        let paths = fs::read_dir(&self.folder).into_iter().flatten().flatten().map(|entry| entry.path());
        paths.filter(|path| path.extension().is_some_and(|ending| ending == "audio")).filter_map(read).collect()
    }

    fn make_room(&self) {
        let state = self.state();
        let mut entries = self.entries();
        entries.sort_by_key(|entry| entry.used);
        let mut size: u64 = entries.iter().map(|entry| entry.size).sum();
        let is_protected = |path: &Path| path.file_stem().is_some_and(|id| state.protected.iter().any(|other| id == other.as_str()));
        for entry in entries.iter().filter(|entry| !is_protected(&entry.path)) {
            if size <= state.limit {
                break;
            }
            if fs::remove_file(&entry.path).is_ok() {
                size -= entry.size;
            }
        }
    }
}

/// Gives the place back, also when the future is dropped halfway
struct Working<'a> {
    cache: &'a Cache,
    id: &'a str,
}

impl Drop for Working<'_> {
    fn drop(&mut self) {
        let waiting = {
            let mut state = self.cache.state();
            state.working.remove(self.id);
            std::mem::take(&mut state.waiting)
        };
        waiting.into_iter().for_each(Waker::wake);
    }
}
