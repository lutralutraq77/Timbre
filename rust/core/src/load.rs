//! Fetches a song into a nameless file, from wherever it is needed first. The decoder reads it while it comes in.

use playback_engine::{Engine, Error};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::os::unix::fs::FileExt;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};
use symphonia::core::io::MediaSource;
use timbre_library::Song;

/// Of a very long song, no more than this waits ahead
const AHEAD: u64 = 64 << 20;
/// Waits between tries while there is no connection, in seconds: about 45 seconds in all
const WAITS: [u64; 6] = [1, 2, 4, 8, 15, 15];

#[derive(Clone, Debug, PartialEq)]
pub struct Trouble {
    pub text: String,
    /// Asking again won't help: the song is gone, or not for this listener
    pub refused: bool,
}

#[derive(Default)]
struct State {
    size: Option<u64>,
    /// The parts that are here, in order and apart
    parts: Vec<(u64, u64)>,
    wanted: u64,
    seconds: Option<f64>,
    trouble: Option<Trouble>,
}

impl State {
    fn add(&mut self, from: u64, to: u64) {
        self.parts.push((from, to));
        self.parts.sort_unstable();
        self.parts = self.parts.drain(..).fold(Vec::new(), |mut parts: Vec<(u64, u64)>, (from, to)| {
            match parts.last_mut() {
                Some(last) if from <= last.1 => last.1 = last.1.max(to),
                _ => parts.push((from, to)),
            }
            parts
        });
    }

    /// How far everything is here from `at` on
    fn end(&self, at: u64) -> u64 {
        self.parts.iter().find(|(from, to)| *from <= at && at < *to).map_or(at, |part| part.1)
    }

    /// What to fetch next: what is missing after the place that is needed, then what is missing before it
    fn gap(&self, size: u64) -> Option<u64> {
        let after = self.end(self.wanted.min(size));
        if after < size { Some(after) } else { Some(self.end(0)).filter(|at| *at < size) }
    }
}

pub struct Load {
    file: File,
    state: Mutex<State>,
    more: Condvar,
    dropped: AtomicBool,
}

impl Load {
    fn new(file: File) -> Arc<Load> {
        Arc::new(Load { file, state: Mutex::default(), more: Condvar::new(), dropped: AtomicBool::new(false) })
    }

    /// A song that is on this device already
    pub fn local(path: &Path) -> Result<Arc<Load>, Trouble> {
        let open = || {
            let file = File::open(path)?;
            let size = file.metadata()?.len();
            Ok::<_, std::io::Error>((file, size))
        };
        let (file, size) = open().map_err(|_| Trouble { text: "This file could not be opened. It may have been moved or deleted.".into(), refused: true })?;
        let load = Load::new(file);
        {
            let mut state = load.state.lock().unwrap();
            state.size = Some(size);
            state.add(0, size);
        }
        Ok(load)
    }

    /// `folder` is for the nameless file, which takes up no space any more once nobody uses it.
    /// `whole` hears when all of the song is here.
    pub fn online(runtime: &tokio::runtime::Handle, engine: Arc<Engine>, song: &Song, folder: &Path, whole: impl FnOnce(Arc<Load>) + Send + 'static) -> Result<Arc<Load>, Trouble> {
        static NUMBER: AtomicU64 = AtomicU64::new(0);
        let make = || {
            std::fs::create_dir_all(folder)?;
            let path = folder.join(format!("{}-{}.part", std::process::id(), NUMBER.fetch_add(1, SeqCst)));
            let file = File::options().read(true).write(true).create(true).truncate(true).open(&path)?;
            std::fs::remove_file(path)?;
            Ok::<_, std::io::Error>(file)
        };
        let load = Load::new(make().map_err(|e| Trouble { text: format!("There is no room to load this song ({e})."), refused: true })?);
        let wanted = crate::downloading::wanted(song);
        let mine = load.clone();
        runtime.spawn(async move {
            if let Err(trouble) = mine.fetch(&engine, &wanted).await {
                mine.state.lock().unwrap().trouble = Some(trouble);
            }
            mine.more.notify_all();
            if mine.whole() {
                whole(mine);
            }
        });
        Ok(load)
    }

    async fn fetch(&self, engine: &Engine, song: &playback_engine::Song) -> Result<(), Trouble> {
        let mut waits = WAITS.iter();
        let mut stream = loop {
            match engine.stream_song(song, &[]).await {
                Ok((stream, _)) => break stream,
                Err(error) => self.wait_for_connection(error, &mut waits).await?,
            }
        };
        if stream.is_live() {
            return Err(Trouble { text: "Live streams can't be played yet.".into(), refused: true });
        }
        let size = stream.size;
        self.state.lock().unwrap().seconds = stream.duration_ms.map(|ms| f64::from(ms) / 1000.0);
        while !self.dropped.load(SeqCst) {
            let (gap, wanted) = {
                let state = self.state.lock().unwrap();
                (state.gap(size), state.wanted)
            };
            let Some(at) = gap else { return Ok(()) };
            if at > wanted + AHEAD {
                tokio::time::sleep(Duration::from_millis(500)).await;
                continue;
            }
            match engine.read(&mut stream, at).await {
                Ok(piece) if piece.is_empty() => return Err(Trouble { text: "The song broke off.".into(), refused: false }),
                Ok(piece) => {
                    self.file.write_all_at(&piece, at).map_err(|e| Trouble { text: format!("There is no room to load this song ({e})."), refused: true })?;
                    let mut state = self.state.lock().unwrap();
                    state.size = Some(size);
                    state.add(at, at + piece.len() as u64);
                    drop(state);
                    self.more.notify_all();
                    waits = WAITS.iter();
                }
                Err(error) => self.wait_for_connection(error, &mut waits).await?,
            }
        }
        Ok(())
    }

    /// Without a connection it pays to wait a little. Any other trouble goes to the player.
    async fn wait_for_connection(&self, error: Error, waits: &mut std::slice::Iter<'_, u64>) -> Result<(), Trouble> {
        let refused = matches!(error, Error::Unavailable(_) | Error::AgeRestricted(_) | Error::InvalidId);
        let text = crate::downloading::for_people(&error);
        match waits.next() {
            Some(seconds) if matches!(error, Error::Offline(_)) && !self.dropped.load(SeqCst) => {
                tokio::time::sleep(Duration::from_secs(*seconds)).await;
                Ok(())
            }
            _ => Err(Trouble { text, refused }),
        }
    }

    pub fn seconds(&self) -> Option<f64> {
        self.state.lock().unwrap().seconds
    }
    pub fn trouble(&self) -> Option<Trouble> {
        self.state.lock().unwrap().trouble.clone()
    }
    /// Is all of it here?
    pub fn whole(&self) -> bool {
        let state = self.state.lock().unwrap();
        state.size.is_some_and(|size| state.end(0) >= size)
    }

    /// In bytes, once all of it is here
    pub fn length(&self) -> Option<u64> {
        self.whole().then(|| self.state.lock().unwrap().size).flatten()
    }
    /// A piece of a song that is all here
    pub fn copy(&self, at: u64) -> std::io::Result<Vec<u8>> {
        let mut piece = vec![0; 1 << 19];
        let count = self.file.read_at(&mut piece, at)?;
        piece.truncate(count);
        Ok(piece)
    }

    /// Reads what is there at `at`, and waits for it if it still has to come
    fn read_at(&self, into: &mut [u8], at: u64, stop: &AtomicBool) -> std::io::Result<usize> {
        let mut state = self.state.lock().unwrap();
        state.wanted = at;
        loop {
            if state.size.is_some_and(|size| at >= size) || into.is_empty() {
                return Ok(0);
            }
            let end = state.end(at);
            if end > at {
                drop(state);
                let count = into.len().min((end - at) as usize);
                return self.file.read_at(&mut into[..count], at);
            }
            if let Some(trouble) = &state.trouble {
                return Err(std::io::Error::other(trouble.text.clone()));
            }
            if stop.load(SeqCst) {
                return Err(std::io::Error::other("stopped"));
            }
            state = self.more.wait_timeout(state, Duration::from_millis(100)).unwrap().0;
        }
    }

    /// The size, once it is known
    pub fn size(&self, stop: &AtomicBool) -> Result<u64, String> {
        self.read_at(&mut [0], 0, stop).map_err(|e| e.to_string())?;
        self.state.lock().unwrap().size.ok_or("nothing came".into())
    }
}

/// What one decoder reads. The fetching ends when the last one that uses a song is gone.
pub struct Source {
    pub load: Arc<Load>,
    pub position: u64,
    pub size: u64,
    /// Reading straight on is faster at the start of a song: jumping, the reader first looks at its end
    pub jumps: bool,
    pub stop: Arc<AtomicBool>,
}

impl Read for Source {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        let count = self.load.read_at(into, self.position, &self.stop)?;
        self.position += count as u64;
        Ok(count)
    }
}

impl Seek for Source {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        self.position = match to {
            SeekFrom::Start(at) => at,
            SeekFrom::Current(by) => self.position.saturating_add_signed(by),
            SeekFrom::End(by) => self.size.saturating_add_signed(by),
        };
        Ok(self.position)
    }
}

impl MediaSource for Source {
    fn is_seekable(&self) -> bool {
        self.jumps
    }
    fn byte_len(&self) -> Option<u64> {
        Some(self.size)
    }
}

/// Holds on to a song. When the last holder lets go, fetching stops.
#[derive(Clone)]
pub struct Held(Arc<Guard>);
struct Guard(Arc<Load>, Instant);
impl Drop for Guard {
    fn drop(&mut self) {
        self.0.dropped.store(true, SeqCst);
    }
}
impl Held {
    pub fn new(load: Arc<Load>) -> Held {
        Held(Arc::new(Guard(load, Instant::now())))
    }
    pub fn load(&self) -> &Arc<Load> {
        &self.0 .0
    }
    pub fn age(&self) -> Duration {
        self.0 .1.elapsed()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fetches_what_is_needed_first_and_then_the_rest() {
        let mut state = State::default();
        assert_eq!(state.gap(100), Some(0));
        state.add(0, 20);
        assert_eq!(state.gap(100), Some(20));
        state.wanted = 60;
        assert_eq!(state.gap(100), Some(60));
        state.add(60, 90);
        assert_eq!(state.gap(100), Some(90));
        state.add(90, 100);
        assert_eq!(state.gap(100), Some(20), "then the part that was jumped over");
        state.add(20, 70);
        assert_eq!((state.gap(100), state.parts.as_slice()), (None, &[(0, 100)][..]));
    }
}
