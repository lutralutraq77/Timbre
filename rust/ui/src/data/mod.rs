//! What the screens show. They get everything through the functions here: from the core in the app,
//! and made-up data in a browser, for looking at the screens on their own.

mod core;
mod library;
#[cfg(feature = "made-up")]
mod sample;

pub use core::Sleep as Sleeping;
pub use library::{Artist, Book, Library};
pub use timbre_library::{AlbumRef, ArtistRef};

use crate::web;
use serde::{Deserialize, Serialize};
use std::rc::Rc;

pub type Found = timbre_library::Found<SongRef>;
pub type ArtistPage = timbre_library::ArtistPage<SongRef>;
pub type AlbumPage = timbre_library::AlbumPage<SongRef>;

pub type SongRef = Rc<Song>;

/// A song or a chapter of an audiobook. Text that isn't known is empty.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "timbre_library::Song", into = "timbre_library::Song")]
pub struct Song {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub artist_id: String,
    pub album: String,
    pub album_id: String,
    pub year: String,
    pub track: u32,
    pub seconds: u32,
    pub format: String,
    pub bytes: u64,
    pub bitrate: u32,
    /// 0 for what isn't known, here too
    pub sample_rate: u32,
    pub channels: u32,
    pub days_since_added: u32,
    pub online: bool,
    pub downloaded: bool,
    /// The song on YouTube that a download came from
    pub source_id: String,
    pub book: bool,
    pub narrator: String,
    pub artwork: String,
    /// YouTube's line of artist, views and likes, which the lock screen shows
    pub byline: String,
}

impl Song {
    pub fn album_name(&self) -> &str {
        if self.album.is_empty() { "Singles" } else { &self.album }
    }
    pub fn format_name(&self) -> &str {
        match (self.format.as_str(), self.online) {
            ("", true) => "Stream",
            ("", false) => "Audio",
            (format, _) => format,
        }
    }
}

impl timbre_library::Queued for Song {
    fn id(&self) -> &str {
        &self.id
    }
    fn source_id(&self) -> &str {
        &self.source_id
    }
    fn book(&self) -> bool {
        self.book
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub songs: Vec<SongRef>,
}

/// Everything that was saved when the app was last open
pub struct Saved {
    pub songs: Vec<SongRef>,
    pub favourites: Vec<SongRef>,
    pub playlists: Vec<Playlist>,
    pub queue: Vec<SongRef>,
    pub history: Vec<String>,
    /// Seconds into a chapter
    pub positions: Vec<(String, u32)>,
    pub plays: Vec<(String, u32)>,
    /// Photos of artists, by name
    pub faces: std::collections::HashMap<String, String>,
    /// Those of them that need no second look
    pub sure_faces: std::collections::HashSet<String>,
    pub volume: u32,
    pub paper: bool,
    /// On a computer, instead of the sidebar
    pub top_bar: bool,
    /// On a computer: no titles of audiobooks for Discord
    pub hide_books: bool,
    pub css: String,
    pub cache_limit: u32,
    /// The number of the chosen sound output, empty for the usual one
    pub output: String,
}

/// The core's answer, or a made-up one in a browser
macro_rules! either {
    ($core:expr, $made_up:expr) => {{
        #[cfg(feature = "made-up")]
        if !web::has_core() {
            return $made_up;
        }
        $core
    }};
}

/// Asks the same of either
macro_rules! from {
    ($($(#[$doc:meta])* $name:ident($($part:ident: $kind:ty),*) -> $answer:ty;)*) => {
        $($(#[$doc])* pub async fn $name($($part: $kind),*) -> $answer {
            either!(core::$name($($part),*).await, sample::$name($($part),*).await)
        })*
    };
}

from! {
    search(query: String) -> Result<Found, String>;
    suggest(query: String) -> Vec<String>;
    /// Songs for a mood, or "All"
    discover(mood: String) -> Result<Vec<SongRef>, String>;
    related(song: SongRef) -> Result<Vec<SongRef>, String>;
    artist_page(artist: ArtistRef) -> Result<ArtistPage, String>;
    /// Their photo, sooner than their whole page
    artist_face(artist: ArtistRef) -> Result<ArtistRef, String>;
    /// All songs in the list that an artist's page named
    artist_songs(list: String) -> Result<Vec<SongRef>, String>;
    album_page(album: AlbumRef) -> Result<AlbumPage, String>;
}

pub use core::{ask, save, save_face, state, tell, LastFm};
#[cfg(feature = "made-up")]
pub use sample::{download, import};

pub fn load() -> Saved {
    either!(core::load(), sample::load())
}

pub fn file_of(song: &Song) -> String {
    either!(core::file_of(song), sample::file_of(song))
}

/// Number and name of each
pub async fn sound_outputs() -> Vec<(String, String)> {
    either!(ask("outputs", ()).await.unwrap_or_default(), sample::sound_outputs())
}

/// Bytes and number of songs kept for playing offline
pub async fn cache() -> (u64, u32) {
    either!(ask("cache", ()).await.unwrap_or_default(), sample::cache())
}

pub fn update_status() -> String {
    either!(format!("This is version {}", core::version()), sample::update_status())
}
