//! Everything Timbre remembers, described once for the core and the screens, and read from the
//! files of today's Android app.
//!
//! Nothing may be lost: every part keeps what it doesn't know under `other`, and what can't be read
//! at all is kept as it was under `unreadable`.

mod online;
mod queue;
mod today;

pub use online::{AlbumPage, AlbumRef, ArtistPage, ArtistRef, Found};
pub use queue::{Queue, Queued};
pub use today::{open, Opened};

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// Today's app writes some unknown numbers as `null`, and the year of a song from an online album's
/// page as text: "2019".
///
/// One field that makes no sense must not hide a whole song, so it counts as unknown.
fn number<'de, D: Deserializer<'de>>(from: D) -> Result<f64, D::Error> {
    Ok(roughly(&Value::deserialize(from)?))
}

/// "3/12", as some files number their tracks, is 3
fn roughly(value: &Value) -> f64 {
    let start = |text: &str| text.trim().split(|c: char| !c.is_ascii_digit()).next().and_then(|digits| digits.parse().ok());
    as_number(value).or_else(|| value.as_str().and_then(start)).unwrap_or(0.0)
}

fn numbers<'de, D: Deserializer<'de>>(from: D) -> Result<BTreeMap<String, f64>, D::Error> {
    let all = Option::<BTreeMap<String, Value>>::deserialize(from)?.unwrap_or_default();
    Ok(all.into_iter().map(|(id, value)| (id, roughly(&value))).collect())
}

fn kind<'de, D: Deserializer<'de>>(from: D) -> Result<Kind, D::Error> {
    Ok(if Value::deserialize(from)? == "local" { Kind::Local } else { Kind::Youtube })
}

fn yes<'de, D: Deserializer<'de>>(from: D) -> Result<bool, D::Error> {
    Ok(match Value::deserialize(from)? {
        Value::Bool(yes) => yes,
        Value::Number(number) => number.as_f64() != Some(0.0),
        Value::String(text) => text == "true",
        _ => false,
    })
}

fn as_number(value: &Value) -> Option<f64> {
    match value {
        Value::Null => Some(0.0),
        Value::Number(number) => number.as_f64(),
        Value::String(text) if text.trim().is_empty() => Some(0.0),
        Value::String(text) => text.trim().parse().ok().filter(|number: &f64| number.is_finite()),
        _ => None,
    }
}

fn text<'de, D: Deserializer<'de>>(from: D) -> Result<String, D::Error> {
    Ok(match Value::deserialize(from)? {
        Value::String(text) => text,
        Value::Number(number) => number.to_string(),
        _ => String::new(),
    })
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// A file on this device
    Local,
    #[default]
    Youtube,
}

/// A song or a chapter of an audiobook. Text that isn't known is empty, a number is 0.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Song {
    /// YouTube's id, `local:` and a name, or that with `:chapter:` and a number
    pub id: String,
    #[serde(deserialize_with = "kind")]
    pub kind: Kind,
    #[serde(deserialize_with = "text")]
    pub title: String,
    #[serde(deserialize_with = "text")]
    pub artist: String,
    #[serde(deserialize_with = "text")]
    pub artist_id: String,
    #[serde(deserialize_with = "text")]
    pub album: String,
    #[serde(deserialize_with = "number")]
    pub year: f64,
    #[serde(deserialize_with = "number")]
    pub track_number: f64,
    /// In seconds
    #[serde(deserialize_with = "number")]
    pub duration: f64,
    #[serde(deserialize_with = "text")]
    pub format: String,
    /// In bytes
    #[serde(deserialize_with = "number")]
    pub size: f64,
    #[serde(deserialize_with = "number")]
    pub bitrate: f64,
    #[serde(deserialize_with = "number")]
    pub sample_rate: f64,
    #[serde(deserialize_with = "number")]
    pub channels: f64,
    #[serde(deserialize_with = "yes")]
    pub book: bool,
    #[serde(deserialize_with = "text")]
    pub narrator: String,
    #[serde(deserialize_with = "text")]
    pub description: String,
    /// Where a chapter starts and ends in its file, in seconds
    #[serde(deserialize_with = "number")]
    pub start_time: f64,
    #[serde(deserialize_with = "number")]
    pub end_time: f64,
    /// Milliseconds since 1970
    #[serde(deserialize_with = "number")]
    pub added: f64,
    #[serde(deserialize_with = "yes")]
    pub downloaded: bool,
    /// The song on YouTube that a download came from
    #[serde(deserialize_with = "text")]
    pub source_id: String,
    #[serde(deserialize_with = "text")]
    pub artwork: String,
    #[serde(deserialize_with = "text")]
    pub source_artwork: String,
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub tracks: Songs,
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

/// A list of songs. One that can't be read doesn't take the others with it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Songs {
    pub songs: Vec<Song>,
    /// Entries that are no song, and where they stood
    pub unreadable: Vec<(usize, Value)>,
}

impl<'de> Deserialize<'de> for Songs {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let mut list = Songs::default();
        for (place, value) in Vec::<Value>::deserialize(from)?.into_iter().enumerate() {
            match Song::deserialize(&value) {
                Ok(song) if !song.id.is_empty() => list.songs.push(song),
                _ => list.unreadable.push((place, value)),
            }
        }
        Ok(list)
    }
}

impl Serialize for Songs {
    fn serialize<S: serde::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        let mut all = Vec::with_capacity(self.songs.len() + self.unreadable.len());
        for song in &self.songs {
            all.push(serde_json::to_value(song).map_err(serde::ser::Error::custom)?);
        }
        for (place, value) in &self.unreadable {
            all.insert((*place).min(all.len()), value.clone());
        }
        all.serialize(to)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Repeat {
    #[default]
    Off,
    One,
    All,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Playing {
    pub autoplay: bool,
    pub shuffle: bool,
    pub repeat: Repeat,
    /// From 0 to 1
    pub volume: f64,
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

impl Default for Playing {
    fn default() -> Self {
        Playing { autoplay: true, shuffle: false, repeat: Repeat::Off, volume: 0.7, other: Map::new() }
    }
}

/// The user's choices, and what Timbre counts for each song
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Choices {
    /// "Dark" or "Paper"
    pub theme: String,
    /// The user's own CSS
    #[serde(deserialize_with = "text")]
    pub css_live: String,
    pub cache_mb: f64,
    #[serde(deserialize_with = "text")]
    pub output_id: String,
    /// Seconds into each audiobook chapter, by song id
    #[serde(deserialize_with = "numbers")]
    pub positions: BTreeMap<String, f64>,
    #[serde(deserialize_with = "numbers")]
    pub play_counts: BTreeMap<String, f64>,
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

impl Default for Choices {
    fn default() -> Self {
        Choices { theme: "Dark".into(), css_live: String::new(), cache_mb: 512.0, output_id: String::new(), positions: BTreeMap::new(), play_counts: BTreeMap::new(), other: Map::new() }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Saved {
    pub library: Songs,
    pub favourites: Songs,
    pub playlists: Vec<Playlist>,
    pub queue: Songs,
    /// The song in the queue that was playing, -1 for none
    pub index: i64,
    pub search_history: Vec<String>,
    pub settings: Playing,
    #[serde(rename = "timbre")]
    pub choices: Choices,
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

impl Default for Saved {
    fn default() -> Self {
        Saved { library: Songs::default(), favourites: Songs::default(), playlists: Vec::new(), queue: Songs::default(), index: -1, search_history: Vec::new(), settings: Playing::default(), choices: Choices::default(), other: Map::new() }
    }
}
