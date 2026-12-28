//! Fetches a song into a nameless file, from wherever it is needed first. The decoder reads it while it comes in.

use playback_engine::{Engine, Error, Segment, Stream};
use std::collections::VecDeque;
use std::fs::File;
use std::future::Future;
use std::io::{Read, Seek, SeekFrom};
use std::os::unix::fs::FileExt;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use symphonia::core::io::MediaSource;
use timbre_library::Song;

/// Of a very long song, no more than this waits ahead
const AHEAD: u64 = 64 << 20;
/// Pieces of a live stream that wait ahead, each of a few seconds
const PIECES: usize = 3;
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
    /// Only for a live stream, which has no size and no end
    live: Option<Live>,
}

/// What has come of a broadcast and wasn't decoded yet. Nothing of it is kept after that.
#[derive(Default)]
struct Live {
    pieces: VecDeque<Vec<u8>>,
    over: bool,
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

/// Where the pieces of a live stream come from
trait Pieces {
    /// The piece with this number, or the first one. None when the broadcast is over.
    fn next(&mut self, number: Option<u64>) -> impl Future<Output = Result<Option<Segment>, Error>> + Send;
}

struct YouTube<'a> {
    engine: &'a Engine,
    stream: Stream,
}
impl Pieces for YouTube<'_> {
    async fn next(&mut self, number: Option<u64>) -> Result<Option<Segment>, Error> {
        self.engine.read_live(&mut self.stream, number).await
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

    /// A made-up broadcast: these pieces, and then this
    #[cfg(test)]
    pub fn pretend(runtime: &tokio::runtime::Handle, pieces: Vec<Vec<u8>>, then: Result<(), Error>) -> Arc<Load> {
        struct Pretend(Vec<Vec<u8>>, Result<(), Error>);
        impl Pieces for Pretend {
            async fn next(&mut self, number: Option<u64>) -> Result<Option<Segment>, Error> {
                let number = number.unwrap_or(0);
                match self.0.get(number as usize) {
                    Some(piece) => Ok(Some(Segment { number, bytes: piece.clone() })),
                    None => self.1.clone().map(|()| None),
                }
            }
        }
        let load = Load::new(File::open("/dev/null").unwrap());
        let mine = load.clone();
        runtime.spawn(async move {
            if let Err(trouble) = mine.follow(Pretend(pieces, then)).await {
                mine.state.lock().unwrap().trouble = Some(trouble);
            }
        });
        load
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
            return self.follow(YouTube { engine, stream }).await;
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

    /// Fetches a broadcast piece by piece, never far ahead of what is heard, until it is over or nobody listens.
    async fn follow(&self, mut from: impl Pieces) -> Result<(), Trouble> {
        self.state.lock().unwrap().live = Some(Live::default());
        self.more.notify_all();
        let (mut waits, mut number) = (WAITS.iter(), None);
        while !self.dropped.load(SeqCst) {
            if self.state.lock().unwrap().live.as_ref().is_some_and(|live| live.pieces.len() >= PIECES) {
                tokio::time::sleep(Duration::from_millis(200)).await;
                continue;
            }
            let piece = match from.next(number).await {
                Ok(piece) => piece,
                Err(error) => {
                    self.wait_for_connection(error, &mut waits).await?;
                    continue;
                }
            };
            waits = WAITS.iter();
            let over = piece.is_none();
            if let Some(live) = &mut self.state.lock().unwrap().live {
                live.over = over;
                live.pieces.extend(piece.map(|piece| {
                    number = Some(piece.number + 1);
                    piece.bytes
                }));
            }
            self.more.notify_all();
            if over {
                break;
            }
        }
        Ok(())
    }

    /// The next piece of a live stream, once it is here. None when the broadcast is over.
    pub fn next_piece(&self, stop: &AtomicBool) -> std::io::Result<Option<Vec<u8>>> {
        let mut state = self.state.lock().unwrap();
        loop {
            if let Some(live) = &mut state.live {
                let piece = live.pieces.pop_front();
                if piece.is_some() || live.over {
                    return Ok(piece);
                }
            }
            state = self.wait_for_more(state, stop)?;
        }
    }

    /// Waits a moment for what comes in, unless nothing will
    fn wait_for_more<'a>(&'a self, state: MutexGuard<'a, State>, stop: &AtomicBool) -> std::io::Result<MutexGuard<'a, State>> {
        if let Some(trouble) = &state.trouble {
            return Err(std::io::Error::other(trouble.text.clone()));
        }
        if stop.load(SeqCst) {
            return Err(std::io::Error::other("stopped"));
        }
        Ok(self.more.wait_timeout(state, Duration::from_millis(100)).unwrap().0)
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
            state = self.wait_for_more(state, stop)?;
        }
    }

    /// The size, once it is known. A live stream has none.
    pub fn size(&self, stop: &AtomicBool) -> Result<Option<u64>, String> {
        let mut state = self.state.lock().unwrap();
        while state.live.is_none() && state.size.is_none() {
            state = self.wait_for_more(state, stop).map_err(|e| e.to_string())?;
        }
        Ok(state.size)
    }

    /// Known only once the first of it is on its way
    pub fn is_live(&self) -> bool {
        self.state.lock().unwrap().live.is_some()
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

/// What the decoder reads of a live stream: its pieces one after another, as one file that never ends by itself
pub struct Broadcast {
    pub load: Arc<Load>,
    pub piece: std::io::Cursor<Vec<u8>>,
    /// So many more pieces, and then it says that it ended
    pub left: u32,
    pub stop: Arc<AtomicBool>,
}

impl Read for Broadcast {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        loop {
            let count = self.piece.read(into)?;
            if count > 0 || into.is_empty() || self.left == 0 {
                return Ok(count);
            }
            let Some(piece) = self.load.next_piece(&self.stop)? else { return Ok(0) };
            self.piece = std::io::Cursor::new(piece);
            self.left -= 1;
        }
    }
}

impl Seek for Broadcast {
    fn seek(&mut self, _to: SeekFrom) -> std::io::Result<u64> {
        Err(std::io::Error::other("a live stream can't be jumped in"))
    }
}

impl MediaSource for Broadcast {
    fn is_seekable(&self) -> bool {
        false
    }
    fn byte_len(&self) -> Option<u64> {
        None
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
    #[test]
    fn of_a_broadcast_only_a_little_waits_ahead() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let load = Load::pretend(runtime.handle(), vec![vec![7; 10]; 50], Ok(()));
        let stop = AtomicBool::new(false);
        assert_eq!((load.size(&stop), load.is_live(), load.whole(), load.length()), (Ok(None), true, false, None));
        for left in (0..50).rev() {
            std::thread::sleep(Duration::from_millis(if left > 45 { 250 } else { 0 }));
            assert!(load.state.lock().unwrap().live.as_ref().unwrap().pieces.len() <= PIECES);
            assert_eq!(load.next_piece(&stop).unwrap(), Some(vec![7; 10]));
        }
        assert_eq!(load.next_piece(&stop).unwrap(), None, "the broadcast is over");
    }
}
