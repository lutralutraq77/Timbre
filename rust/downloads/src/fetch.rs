//! Fetches the audio of a song into a file.

use std::fs::{self, File};
use std::future::Future;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// A song's audio on the internet, ready to read
pub struct Remote<S> {
    /// In bytes. 0 for a live stream, which can't be saved.
    pub size: u64,
    pub stream: S,
}

/// Why reading stopped
pub enum Broken<S> {
    /// What to tell the user
    Failed(String),
    /// Another version of the song takes over. Its bytes don't fit the ones already read.
    Replaced(Remote<S>),
}

/// Where songs come from. The app builds this on the playback engine.
pub trait Online: Sync {
    type Stream: Send;
    fn open(&self, id: &str) -> impl Future<Output = Result<Remote<Self::Stream>, String>> + Send;
    /// The next bytes from `at` on, as many as suit the source
    fn read(&self, stream: &mut Self::Stream, at: u64) -> impl Future<Output = Result<Vec<u8>, Broken<Self::Stream>>> + Send;
}

/// A file that is removed again, unless it is kept
pub(crate) struct Partial(PathBuf);

impl Partial {
    /// Beside `path`, so that it can be renamed to it
    pub fn beside(path: &Path) -> Partial {
        static NUMBER: AtomicU64 = AtomicU64::new(0);
        let mut name = path.file_name().unwrap_or_default().to_owned();
        name.push(format!("-{}.part", NUMBER.fetch_add(1, Relaxed)));
        Partial(path.with_file_name(name))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn keep_as(self, path: &Path) -> Result<(), String> {
        fs::rename(&self.0, path).map_err(|e| format!("Could not save downloaded audio: {e}"))
    }
}

impl Drop for Partial {
    fn drop(&mut self) {
        // Gone already if it was kept
        let _ = fs::remove_file(&self.0);
    }
}

/// Removes what an app that was killed left behind.
pub(crate) fn clean(folder: &Path) -> Result<(), String> {
    let cannot = |error: std::io::Error| format!("Cannot open {}: {error}", folder.display());
    fs::create_dir_all(folder).map_err(cannot)?;
    for entry in fs::read_dir(folder).map_err(cannot)?.flatten() {
        if entry.path().extension().is_some_and(|ending| ending == "part") {
            let _ = fs::remove_file(entry.path());
        }
    }
    Ok(())
}

/// YouTube's ids. Anything else could name a file elsewhere.
pub(crate) fn check_id(id: &str) -> Result<(), String> {
    let fits = id.len() == 11 && id.bytes().all(|letter| letter.is_ascii_alphanumeric() || letter == b'_' || letter == b'-');
    if fits { Ok(()) } else { Err("Only songs from YouTube can be downloaded.".into()) }
}

/// `most` is the largest size allowed, in bytes. `progress` hears how much has come, of how much.
pub(crate) async fn fetch<O: Online>(online: &O, id: &str, into: &Partial, most: u64, progress: impl Fn(u64, u64)) -> Result<(), String> {
    let failed = |error: std::io::Error| format!("Could not save downloaded audio: {error}");
    let mut remote = online.open(id).await?;
    let mut replaced = 0;
    'again: loop {
        let size = remote.size;
        if size == 0 {
            return Err("Live streams cannot be downloaded.".into());
        }
        if size > most {
            return Err("Track exceeds offline cache limit".into());
        }
        let mut file = File::create(into.path()).map_err(failed)?;
        let mut at = 0;
        progress(0, size);
        while at < size {
            match online.read(&mut remote.stream, at).await {
                Ok(piece) if piece.is_empty() => return Err("Audio download failed: it ended too early".into()),
                Ok(piece) if piece.len() as u64 > size - at => return Err("Audio download failed: more came than expected".into()),
                Ok(piece) => {
                    file.write_all(&piece).map_err(failed)?;
                    at += piece.len() as u64;
                    progress(at, size);
                }
                Err(Broken::Replaced(other)) if replaced < 3 => {
                    replaced += 1;
                    remote = other;
                    continue 'again;
                }
                Err(Broken::Replaced(_)) => return Err("Audio download failed: it broke off".into()),
                Err(Broken::Failed(why)) => return Err(why),
            }
        }
        return file.sync_all().map_err(failed);
    }
}
