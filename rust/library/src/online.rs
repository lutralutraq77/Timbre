//! What a look at YouTube Music gives. `S` is a song, which the core and the screens hold in their own way.

use serde::{Deserialize, Serialize};

/// An album found online: enough to show a card and to open its page
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AlbumRef {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub artist_id: String,
    pub year: String,
    pub artwork: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ArtistRef {
    pub id: String,
    pub name: String,
    pub artwork: String,
    /// A song of theirs on YouTube, which leads to them where the id isn't known
    #[serde(skip_serializing_if = "String::is_empty")]
    pub song: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Found<S> {
    pub songs: Vec<S>,
    pub artists: Vec<ArtistRef>,
    pub albums: Vec<AlbumRef>,
}

impl<S> Default for Found<S> {
    fn default() -> Self {
        Found { songs: Vec::new(), artists: Vec::new(), albums: Vec::new() }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtistPage<S> {
    /// Empty when only the name led here, so it may be someone else of that name
    #[serde(skip_serializing_if = "String::is_empty")]
    pub id: String,
    pub name: String,
    pub listeners: String,
    pub description: String,
    pub artwork: String,
    pub songs: Vec<S>,
    /// The id of the list with all songs, if there is one
    pub more_songs: String,
    pub albums: Vec<AlbumRef>,
    pub singles: Vec<AlbumRef>,
    pub similar: Vec<ArtistRef>,
}

impl<S> Default for ArtistPage<S> {
    fn default() -> Self {
        let text = String::new;
        ArtistPage { id: text(), name: text(), listeners: text(), description: text(), artwork: text(), songs: Vec::new(), more_songs: text(), albums: Vec::new(), singles: Vec::new(), similar: Vec::new() }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AlbumPage<S> {
    pub album: AlbumRef,
    pub songs: Vec<S>,
}

impl<S> Default for AlbumPage<S> {
    fn default() -> Self {
        AlbumPage { album: AlbumRef::default(), songs: Vec::new() }
    }
}
