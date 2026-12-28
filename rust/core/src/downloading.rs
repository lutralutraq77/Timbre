//! Saves songs from YouTube, and says how far they are

use crate::store::Store;
use playback_engine::{Engine, Error, Stream};
use serde::Serialize;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};
use timbre_downloads::{Broken, Cache, Downloads, Online, Remote};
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

    pub fn begin(self: &Arc<Self>, runtime: &tokio::runtime::Handle, song: Song) {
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
            let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as f64;
            let done = mine.folder.download(&online, &mine.cache, &wanted_song, now, progress).await;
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

    pub fn cancel(&self, id: &str) {
        if let Some(task) = self.jobs().remove(id).and_then(|job| job.task) {
            task.abort();
        }
    }
}
