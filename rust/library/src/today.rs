//! Reads the folder `desktop` of today's Android app. It never writes there.

use crate::{as_number, Saved, Song};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

/// The library of today's app, and how well it was understood
#[derive(Debug)]
pub struct Opened {
    pub saved: Saved,
    /// Where the audio of a local song is: a path, or a `content://` address of Android's
    pub files: BTreeMap<String, String>,
    /// Finished downloads by YouTube id. A few may not be in the library yet.
    pub downloads: BTreeMap<String, Song>,
    /// Places where writing it back would not give the same again
    pub differences: Vec<String>,
}

/// Opens the folder that holds `library.json`, `files.json` and `downloads.json`.
pub fn open(folder: &Path) -> Result<Opened, String> {
    let whole = read(folder, "library.json")?.ok_or("there is no library.json")?;
    let saved: Saved = serde_json::from_value(whole.clone()).map_err(|e| format!("library.json: {e}"))?;
    let mut differences = Vec::new();
    compare("library.json", &whole, &serde_json::to_value(&saved).map_err(|e| e.to_string())?, &mut differences);

    let files = read(folder, "files.json")?.unwrap_or(Value::Object(Map::new()));
    let files = serde_json::from_value(files).map_err(|e| format!("files.json: {e}"))?;

    let whole = read(folder, "downloads.json")?.unwrap_or(Value::Object(Map::new()));
    let downloads: BTreeMap<String, Song> = serde_json::from_value(whole.clone()).map_err(|e| format!("downloads.json: {e}"))?;
    compare("downloads.json", &whole, &serde_json::to_value(&downloads).map_err(|e| e.to_string())?, &mut differences);
    Ok(Opened { saved, files, downloads, differences })
}

/// Older Androids set the last good version aside as `.bak` while they write, so that one counts if
/// it's there. Newer ones write to `.new` first, which counts for nothing until it's renamed.
fn read(folder: &Path, name: &str) -> Result<Option<Value>, String> {
    let aside = folder.join(format!("{name}.bak"));
    let path = if aside.exists() { aside } else { folder.join(name) };
    if !path.exists() {
        return Ok(None);
    }
    let bytes = fs::read(&path).map_err(|e| format!("{name}: {e}"))?;
    serde_json::from_slice(&bytes).map(Some).map_err(|e| format!("{name}: {e}"))
}

/// Notes what is in `before` but missing or different in `after`. More in `after` is no loss.
fn compare(place: &str, before: &Value, after: &Value, found: &mut Vec<String>) {
    match (before, after) {
        (Value::Object(a), Value::Object(b)) => {
            for (key, value) in a {
                compare(&format!("{place} › {key}"), value, b.get(key).unwrap_or(&Value::Null), found);
            }
        }
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            for (number, (a, b)) in a.iter().zip(b).enumerate() {
                compare(&format!("{place} › {}", number + 1), a, b, found);
            }
        }
        // 3, 3.0 and "3" are the same, and unknown is written as 0 or empty
        (a, Value::Number(b)) if as_number(a) == b.as_f64() => {}
        (Value::Null, Value::String(b)) if b.is_empty() => {}
        (a, b) if a == b => {}
        _ => found.push(place.into()),
    }
}

impl Opened {
    /// The file of a song, if it's one of the app's own and not one that Android looks after
    pub fn path(&self, id: &str) -> Option<PathBuf> {
        self.files.get(id).filter(|place| place.starts_with('/')).map(PathBuf::from)
    }

    /// Entries in any list that are no song as far as this code knows. They are kept, but not shown.
    pub fn unreadable(&self) -> usize {
        let saved = &self.saved;
        let lists = [&saved.library, &saved.favourites, &saved.queue].into_iter().chain(saved.playlists.iter().map(|list| &list.tracks));
        lists.map(|list| list.unreadable.len()).sum()
    }

    /// Why something was not understood, without what is in it: safe to share. At most ten of each.
    pub fn problems(&self) -> Vec<String> {
        let saved = &self.saved;
        let lists = [&saved.library, &saved.favourites, &saved.queue].into_iter().chain(saved.playlists.iter().map(|list| &list.tracks));
        let unread = lists.flat_map(|list| &list.unreadable).map(|(_, value)| format!("not read: {}", shape(value)));
        let changed = self.differences.iter().map(|place| {
            // Further down stand ids, except the names of a song's fields, which follow its number
            let parts: Vec<&str> = place.split(" › ").collect();
            let field = parts.len() > 3 && parts[parts.len() - 2].parse::<usize>().is_ok();
            let start = parts[..parts.len().min(3)].join(" › ");
            if field { format!("would change: {start} … {}", parts[parts.len() - 1]) } else { format!("would change: {start}") }
        });
        unread.take(10).chain(changed.take(10)).collect()
    }

    /// Local songs in the library whose place isn't known
    pub fn without_file(&self) -> usize {
        self.saved.library.songs.iter().filter(|song| song.kind == crate::Kind::Local && !self.files.contains_key(&song.id)).count()
    }
}

/// The shape of an entry without what is in it: "id: number, title: text"
fn shape(value: &Value) -> String {
    let kind = |value: &Value| match value {
        Value::Null => "nothing",
        Value::Bool(_) => "yes or no",
        Value::Number(_) => "number",
        Value::String(_) => "text",
        Value::Array(_) => "list",
        Value::Object(_) => "group",
    };
    match value {
        Value::Object(fields) => fields.iter().map(|(name, value)| format!("{name}: {}", kind(value))).collect::<Vec<_>>().join(", "),
        value => kind(value).into(),
    }
}

/// Numbers only, no names: safe to share
impl fmt::Display for Opened {
    fn fmt(&self, to: &mut fmt::Formatter) -> fmt::Result {
        let saved = &self.saved;
        let songs = &saved.library.songs;
        let books = songs.iter().filter(|song| song.book).count();
        let in_playlists: usize = saved.playlists.iter().map(|list| list.tracks.songs.len()).sum();
        writeln!(to, "library: {} songs and {books} audiobook chapters, {} of them downloads", songs.len() - books, songs.iter().filter(|song| song.downloaded).count())?;
        writeln!(to, "favourites: {}", saved.favourites.songs.len())?;
        writeln!(to, "playlists: {} with {in_playlists} songs", saved.playlists.len())?;
        writeln!(to, "queue: {} songs, at number {}", saved.queue.songs.len(), saved.index + 1)?;
        writeln!(to, "audiobook positions: {}, play counts: {}, searches: {}", saved.choices.positions.len(), saved.choices.play_counts.len(), saved.search_history.len())?;
        writeln!(to, "own CSS: {} characters", saved.choices.css_live.chars().count())?;
        writeln!(to, "local songs without a file: {}", self.without_file())?;
        write!(to, "could not be read: {}, would change: {}", self.unreadable(), self.differences.len())
    }
}
