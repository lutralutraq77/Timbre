//! What the screens show. They get everything through the functions here, which return made-up data
//! until the Rust core takes their place.

mod library;
mod sample;

pub use library::{Artist, Book, Library};
pub use sample::*;

use std::rc::Rc;

pub type SongRef = Rc<Song>;

/// A song or a chapter of an audiobook. Text that isn't known is empty.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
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
    pub days_since_added: u32,
    pub online: bool,
    pub downloaded: bool,
    /// The song on YouTube that a download came from
    pub source_id: String,
    pub book: bool,
    pub narrator: String,
    pub artwork: String,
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

#[derive(Clone, Debug, PartialEq)]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub songs: Vec<SongRef>,
}

/// An album or artist found online: enough to show a card and to open its page
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AlbumRef {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub artist_id: String,
    pub year: String,
    pub artwork: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ArtistRef {
    pub id: String,
    pub name: String,
    pub artwork: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    pub songs: Vec<SongRef>,
    pub artists: Vec<ArtistRef>,
    pub albums: Vec<AlbumRef>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ArtistPage {
    pub name: String,
    pub listeners: String,
    pub description: String,
    pub artwork: String,
    pub songs: Vec<SongRef>,
    pub more_songs: bool,
    pub albums: Vec<AlbumRef>,
    pub singles: Vec<AlbumRef>,
    pub similar: Vec<ArtistRef>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AlbumPage {
    pub album: AlbumRef,
    pub songs: Vec<SongRef>,
}

/// Everything that was saved when the app was last open
pub struct Saved {
    pub songs: Vec<SongRef>,
    pub favourites: Vec<SongRef>,
    pub playlists: Vec<Playlist>,
    pub queue: Vec<SongRef>,
    pub history: Vec<String>,
    pub positions: Vec<(String, u32)>,
    pub plays: Vec<(String, u32)>,
}
