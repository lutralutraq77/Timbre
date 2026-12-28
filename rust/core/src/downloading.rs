//! Saves songs from YouTube, and says how far they are

use crate::store::Store;
use crate::own_files::{move_file, now, read, Elsewhere};
use playback_engine::{Engine, Error, Stream};
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use timbre_downloads::{Broken, Cache, Downloaded, Downloads, Online, Remote};
use timbre_library::Song;
use tokio::task::AbortHandle;

/// Where songs come from: the playback engine, which finds another way when one is refused
pub struct YouTube {
    engine: Arc<Engine>,
    song: playback_engine::Song,
}

impl YouTube {
    pub fn new(engine: Arc<Engine>, song: &Song) -> YouTube {
        YouTube { engine, song: wanted(song) }
    }
}

/// The routes tried come after a semicolon, and are of no use to the user
pub fn for_people(error: &Error) -> String {
    let text = error.to_string().split(';').next().unwrap_or_default().to_string();
    let mut letters = text.chars();
    letters.next().map(|first| first.to_uppercase().collect::<String>() + letters.as_str() + ".").unwrap_or_default()
}

fn remote(stream: Stream) -> Remote<Stream> {
    Remote { size: stream.size, stream }
}

impl Online for YouTube {
    type Stream = Stream;
    async fn open(&self, _id: &str) -> Result<Remote<Stream>, String> {
        let (stream, _) = self.engine.stream_song(&self.song, &[]).await.map_err(|e| for_people(&e))?;
        if stream.is_live() {
            return Err("Live streams can't be saved.".into());
        }
        Ok(remote(stream))
    }
    async fn read(&self, stream: &mut Stream, at: u64) -> Result<Vec<u8>, Broken<Stream>> {
        self.engine.read(stream, at).await.map_err(|error| match error {
            Error::OtherVersion(other) => Broken::Replaced(remote(*other)),
            error => Broken::Failed(for_people(&error)),
        })
    }
}

/// What the engine wants to know about a song
pub fn wanted(song: &Song) -> playback_engine::Song {
    playback_engine::Song {
        video_id: song.id.clone(),
        title: song.title.clone(),
        artist: song.artist.clone(),
        duration_ms: (song.duration > 0.0).then_some((song.duration * 1000.0) as u32),
    }
}

/// A download on its way
#[derive(Clone, Serialize)]
pub struct Job {
    pub song: Song,
    pub label: String,
    #[serde(skip)]
    task: Option<AbortHandle>,
}

pub struct Downloading {
    folder: Downloads,
    cache: Arc<Cache>,
    engine: Arc<Engine>,
    store: Arc<Store>,
    jobs: Mutex<BTreeMap<String, Job>>,
    messages: Mutex<Vec<String>>,
}

impl Downloading {
    pub fn new(folder: Downloads, cache: Arc<Cache>, engine: Arc<Engine>, store: Arc<Store>) -> Arc<Downloading> {
        Arc::new(Downloading { folder, cache, engine, store, jobs: Mutex::default(), messages: Mutex::default() })
    }

    fn jobs(&self) -> MutexGuard<'_, BTreeMap<String, Job>> {
        self.jobs.lock().unwrap_or_else(|broken| broken.into_inner())
    }
    pub fn all(&self) -> Vec<Job> {
        self.jobs().values().cloned().collect()
    }
    pub fn busy(&self) -> bool {
        !self.jobs().is_empty()
    }
    /// To tell the user, each of them once
    pub fn messages(&self) -> Vec<String> {
        std::mem::take(&mut *self.messages.lock().unwrap_or_else(|broken| broken.into_inner()))
    }
    fn say(&self, text: String) {
        self.messages.lock().unwrap_or_else(|broken| broken.into_inner()).push(text);
    }

    pub fn begin(self: &Arc<Self>, runtime: &tokio::runtime::Handle, song: Song, elsewhere: Option<(Elsewhere, String)>) {
        if self.store.is_downloaded(&song.id) {
            return self.say("Already downloaded".into());
        }
        let id = song.id.clone();
        let mut jobs = self.jobs();
        if jobs.contains_key(&id) {
            return;
        }
        let (mine, wanted_song) = (self.clone(), song.clone());
        jobs.insert(id.clone(), Job { song, label: "Preparing download…".into(), task: None });
        let task = runtime.spawn(async move {
            let id = wanted_song.id.clone();
            let online = YouTube::new(mine.engine.clone(), &wanted_song);
            let progress = |come: u64, all: u64| {
                if let Some(job) = mine.jobs().get_mut(&id) {
                    job.label = format!("Downloading {}%", come * 100 / all.max(1));
                }
            };
            let done = match elsewhere {
                None => mine.folder.download(&online, &mine.cache, &wanted_song, now(), progress).await,
                Some((elsewhere, covers)) => match mine.ask_place(&online, &wanted_song, elsewhere.choose).await {
                    Ok(Some(place)) => match mine.folder.download(&online, &mine.cache, &wanted_song, now(), progress).await {
                        Ok(saved) if !mine.keep(&id) => {
                            let _ = std::fs::remove_file(saved.path);
                            return;
                        }
                        Ok(saved) => tokio::task::spawn_blocking(move || put_elsewhere(saved, place, elsewhere.finish, &covers)).await.unwrap_or(Err("Could not save downloaded audio.".into())),
                        Err(why) => Err(why),
                    },
                    Ok(None) => {
                        mine.jobs().remove(&id);
                        return;
                    }
                    Err(why) => Err(why),
                },
            };
            // Cancelled in the last moment: then nobody wants it any more
            let wanted = mine.jobs().remove(&id).is_some();
            match done {
                Ok(saved) if wanted => {
                    mine.store.add_download(saved.song, saved.path);
                    mine.say("Downloaded".into());
                }
                Ok(saved) => drop(std::fs::remove_file(saved.path)),
                Err(error) => mine.say(error),
            }
        });
        if let Some(job) = jobs.get_mut(&id) {
            job.task = Some(task.abort_handle());
        }
    }

    /// Asks the user, with a name that fits the kind of file YouTube has
    async fn ask_place(&self, online: &YouTube, song: &Song, choose: Box<dyn FnOnce(String) -> Option<PathBuf> + Send>) -> Result<Option<PathBuf>, String> {
        let webm = match self.cache.get(&song.id) {
            Some(file) => timbre_convert::file_name(song, &file, timbre_convert::Format::Original)?.ends_with(".webm"),
            None => online.open(&song.id).await?.stream.mime.contains("webm"),
        };
        let name = timbre_convert::safe(&song.title) + if webm { ".webm" } else { ".m4a" };
        tokio::task::spawn_blocking(move || choose(name)).await.map_err(|why| why.to_string())
    }

    pub fn cancel(&self, id: &str) {
        let mut jobs = self.jobs();
        if let Some(task) = jobs.get_mut(id).and_then(|job| job.task.take()) {
            jobs.remove(id);
            task.abort();
        }
    }

    /// The file is about to go where the user wants it, so from here on this can't be cancelled.
    /// The answer is no if that has happened already.
    fn keep(&self, id: &str) -> bool {
        self.jobs().get_mut(id).map(|job| job.task = None).is_some()
    }
}

/// The file goes to its place, and the library learns what is in it there
fn put_elsewhere(mut saved: Downloaded, place: PathBuf, finish: Box<dyn FnOnce(&Song, &Path) + Send>, covers: &str) -> Result<Downloaded, String> {
    let ending = |path: &Path| path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    let done = if ending(&place) != ending(&saved.path) {
        Err(format!("Save this audio with the .{} extension, then retry.", ending(&saved.path)))
    } else {
        move_file(&saved.path, &place).map_err(|why| format!("Could not save downloaded audio: {why}"))
    };
    if let Err(why) = done {
        let _ = std::fs::remove_file(&saved.path);
        return Err(why);
    }
    finish(&saved.song, &place);
    // Its size changes with its tags, and it may have a cover
    if let Some(new) = read(&place, &saved.song.id, false, covers, None).ok().and_then(|songs| songs.into_iter().next()) {
        (saved.song.size, saved.song.bitrate) = (new.size, new.bitrate);
        if !new.artwork.is_empty() {
            saved.song.artwork = new.artwork;
        }
    }
    saved.path = place;
    Ok(saved)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_on_its_way_to_its_place_can_not_be_cancelled() {
        let home = std::env::temp_dir().join(format!("timbre-keep-{}", std::process::id()));
        let core = crate::Core::start(&home.join("library"), &home.join("scratch")).unwrap();
        let mine = &core.downloading;
        let task = core.runtime.spawn(std::future::pending::<()>());
        for id in ["one", "two"] {
            mine.jobs().insert(id.into(), Job { song: Song::default(), label: String::new(), task: Some(task.abort_handle()) });
        }
        mine.cancel("one");
        assert!(!mine.keep("one") && mine.keep("two"));
        mine.cancel("two");
        assert_eq!(mine.all().len(), 1);
    }
}
