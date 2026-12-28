//! Throwaway: does the Rust engine play on a phone, from song to song, with the screen off?
//! See ../README.md.

mod player;
#[cfg(target_os = "android")]
mod android;

use playback_engine::{Engine, Options};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

pub use player::Player;

#[derive(Clone, Debug)]
pub struct Song {
    /// YouTube's id, or the path of a file, for trying the player without YouTube
    pub id: String,
    pub name: String,
    /// How long it should be, 0 if the list doesn't say
    pub seconds: u32,
}

/// "Artist - Title [Album] 278s Etc29mMOaLU", as in the lists of the engine's song test
pub fn read_list(text: &str) -> Vec<Song> {
    text.lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| {
            let (rest, id) = line.trim().rsplit_once(' ')?;
            let name = rest.rsplit_once(" [").map_or(rest, |(name, _)| name);
            let seconds = rest.rsplit_once(' ').and_then(|(_, last)| last.strip_suffix('s')?.parse().ok()).unwrap_or(0);
            Some(Song { id: id.into(), name: name.into(), seconds })
        })
        .collect()
}

pub struct App {
    pub runtime: tokio::runtime::Runtime,
    pub engine: Engine,
    pub log: Log,
}

pub struct Log {
    start: Instant,
    lines: Mutex<Vec<String>>,
}

impl Log {
    pub fn add(&self, text: impl AsRef<str>) {
        let seconds = self.start.elapsed().as_secs();
        let line = format!("{:02}:{:02}:{:02} {}", seconds / 3600, seconds / 60 % 60, seconds % 60, text.as_ref());
        self.lines.lock().unwrap().push(line);
    }

    pub fn text(&self) -> String {
        self.lines.lock().unwrap().join("\n")
    }
}

static APP: OnceLock<Arc<App>> = OnceLock::new();

pub fn app() -> Arc<App> {
    APP.get_or_init(|| {
        let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
        let engine = {
            let _inside = runtime.enter();
            Engine::new(Options::default()).expect("the engine starts")
        };
        Arc::new(App { runtime, engine, log: Log { start: Instant::now(), lines: Mutex::default() } })
    })
    .clone()
}

/// Asks for every song and fetches its start and its end, as the engine's own song test does.
pub fn test_engine(app: Arc<App>, songs: Vec<Song>) {
    let handle = app.runtime.handle().clone();
    handle.spawn(async move {
        app.log.add(format!("TEST 1: {} songs", songs.len()));
        app.engine.prepare().await;
        let (mut good, mut times) = (0, Vec::new());
        for (number, song) in songs.iter().enumerate() {
            let started = Instant::now();
            let result = async {
                let mut stream = app.engine.stream(&song.id).await.map_err(|e| e.to_string())?;
                app.engine.read(&mut stream, 0).await.map_err(|e| e.to_string())?;
                let first = started.elapsed();
                let end = stream.size.saturating_sub(1000);
                app.engine.read(&mut stream, end).await.map_err(|e| e.to_string())?;
                Ok::<_, String>((first, stream))
            }
            .await;
            match result {
                Ok((first, stream)) => {
                    good += 1;
                    times.push(first.as_millis());
                    app.log.add(format!("{}. ok {} ms {:?} itag {} {}", number + 1, first.as_millis(), stream.route, stream.itag, song.name));
                }
                Err(error) => app.log.add(format!("{}. NOT PLAYED {} ({}): {}", number + 1, song.name, song.id, error)),
            }
        }
        times.sort();
        let at = |part: usize| times.get(times.len() * part / 10).copied().unwrap_or(0);
        app.log.add(format!("TEST 1 DONE: {good} of {} played, typically {} ms, one in ten at least {} ms", songs.len(), at(5), at(9)));
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_a_list() {
        let songs = super::read_list("# note\nNeil Diamond - Sweet Caroline [Sweet Caroline] 204s GmK5_lnQUbE\n");
        assert_eq!((songs[0].id.as_str(), songs[0].name.as_str(), songs[0].seconds, songs.len()), ("GmK5_lnQUbE", "Neil Diamond - Sweet Caroline", 204, 1));
    }
}
