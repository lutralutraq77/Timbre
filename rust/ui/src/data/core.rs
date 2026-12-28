//! The app's own core, behind the two functions of `web::tell` and `web::ask`

use super::*;
use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use timbre_library::{Choices, Kind, Playing, Repeat, Songs};

impl From<timbre_library::Song> for Song {
    fn from(song: timbre_library::Song) -> Self {
        let whole = |n: f64| n.max(0.0).round() as u32;
        let other = |name: &str| song.other.get(name).and_then(Value::as_str).unwrap_or_default().to_string();
        let days = if song.added > 0.0 { ((web::now() - song.added) / 86_400_000.0).max(0.0) as u32 } else { u32::MAX };
        Song {
            album_id: other("albumId"),
            byline: other("byline"),
            year: if song.year > 0.0 { whole(song.year).to_string() } else { String::new() },
            track: whole(song.track_number),
            seconds: whole(if song.end_time > song.start_time { song.end_time - song.start_time } else { song.duration }),
            bytes: song.size.max(0.0) as u64,
            bitrate: whole(song.bitrate),
            sample_rate: whole(song.sample_rate),
            channels: whole(song.channels),
            days_since_added: days,
            online: song.kind == Kind::Youtube,
            id: song.id, title: song.title, artist: song.artist, artist_id: song.artist_id, album: song.album, format: song.format, downloaded: song.downloaded,
            source_id: song.source_id, book: song.book, narrator: song.narrator, artwork: song.artwork,
        }
    }
}

/// The core puts back what is missing here if it knows the song
impl From<Song> for timbre_library::Song {
    fn from(song: Song) -> Self {
        timbre_library::Song {
            kind: if song.online { Kind::Youtube } else { Kind::Local },
            year: song.year.parse().unwrap_or(0.0),
            track_number: song.track.into(),
            duration: song.seconds.into(),
            size: song.bytes as f64,
            bitrate: song.bitrate.into(),
            sample_rate: song.sample_rate.into(),
            channels: song.channels.into(),
            other: [("albumId".to_string(), Value::from(song.album_id)), ("byline".to_string(), Value::from(song.byline))].into_iter().filter(|(_, id)| id != "").collect(),
            id: song.id, title: song.title, artist: song.artist, artist_id: song.artist_id, album: song.album, format: song.format, downloaded: song.downloaded,
            source_id: song.source_id, book: song.book, narrator: song.narrator, artwork: song.artwork,
            ..timbre_library::Song::default()
        }
    }
}

fn to_ref(songs: Vec<timbre_library::Song>) -> Vec<SongRef> {
    songs.into_iter().map(|song| Rc::new(song.into())).collect()
}

/// What plays, as the core sees it
#[derive(Deserialize)]
pub struct State {
    pub version: u64,
    pub playing: bool,
    pub loading: bool,
    pub elapsed: f64,
    pub duration: f64,
    pub sleep: Sleep,
    pub messages: Vec<String>,
    #[serde(default)]
    pub plays: f64,
    /// Goes up when songs came or went
    pub library: u64,
    pub jobs: Vec<Job>,
    /// What to say about the export that is under way
    pub export: Option<String>,
    pub lastfm: LastFm,
    /// These four only on a computer, where the desktop can change it too
    #[serde(default)]
    pub volume: Option<f64>,
    #[serde(default)]
    pub task: Option<String>,
    #[serde(default)]
    pub discord: crate::care::Discord,
    #[serde(default)]
    pub update: crate::care::Update,
    /// Only when it changed
    pub queue: Option<Queued>,
}

/// The connection to Last.fm
#[derive(Clone, Default, PartialEq, Deserialize)]
pub struct LastFm {
    /// Of the account, once connected
    pub name: Option<String>,
    /// The user still has to say yes in the browser
    pub pending: bool,
    pub error: String,
}

thread_local! {
    static FILES: std::cell::RefCell<BTreeMap<String, String>> = Default::default();
}

/// Where a song is on this device
pub fn file_of(song: &Song) -> String {
    FILES.with_borrow(|files| files.get(&song.id).cloned()).unwrap_or_default()
}

/// A download on its way
#[derive(Deserialize)]
pub struct Job {
    pub song: SongRef,
    pub label: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Sleep {
    Off,
    In { left: f64, minutes: u32 },
    AtEnd,
}

#[derive(Deserialize)]
pub struct Queued {
    pub songs: Vec<SongRef>,
    pub at: usize,
    pub shuffle: bool,
    pub repeat: Repeat,
    pub autoplay: bool,
}

/// Presses a button of the core. What went wrong comes back as a sentence.
pub fn tell(name: &str, about: impl Serialize) -> Result<(), String> {
    web::tell(name, &json!(about).to_string()).map(|_| ())
}

pub fn state(seen: Option<u64>) -> Option<State> {
    serde_json::from_str(&web::tell("state", &json!(seen).to_string()).ok()?).ok()
}

/// Has the core remember a part of what the user changed
pub fn save(part: &str, value: impl Serialize) {
    if web::has_core() {
        let _ = tell("save", json!({ part: value }));
    }
}

impl Serialize for Playlist {
    fn serialize<S: serde::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        json!({ "id": self.id, "name": self.name, "tracks": self.songs }).serialize(to)
    }
}

fn faces(known: Option<&Value>) -> std::collections::HashMap<String, String> {
    let known = known.and_then(Value::as_object).into_iter().flatten();
    known.filter_map(|(name, about)| Some((name.clone(), about["artwork"].as_str().filter(|photo| !photo.is_empty())?.to_string()))).collect()
}

/// The artists whose photo was found through one of their songs. Version 1.0.0 went by the name alone,
/// and so gave MAPHRA the photo of another artist called Maphra.
fn sure_faces(known: Option<&Value>) -> std::collections::HashSet<String> {
    let known = known.and_then(Value::as_object).into_iter().flatten();
    known.filter(|(_, about)| about["sure"] == true).map(|(name, _)| name.clone()).collect()
}

/// Remembers an artist's photo in the way today's app does
pub fn save_face(name: &str, called: &str, description: &str, photo: &str, sure: bool) {
    let mut about = json!({ "artwork": photo, "sure": sure });
    if !called.is_empty() {
        about["name"] = called.into();
        about["description"] = description.into();
    }
    save("artistMetadata", json!({ name: about }));
}

/// The app's own version
pub fn version() -> String {
    web::tell("version", "null").ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
}

pub fn load() -> Saved {
    #[derive(Default, Deserialize)]
    #[serde(rename_all = "camelCase", default)]
    struct Whole {
        library: Songs,
        favourites: Songs,
        playlists: Vec<timbre_library::Playlist>,
        search_history: Vec<String>,
        settings: Playing,
        choices: Choices,
        files: BTreeMap<String, String>,
    }
    let whole: Whole = web::tell("library", "null").ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
    FILES.set(whole.files);
    // The core counts from the start of the file, the screens from the start of the chapter
    let starts: BTreeMap<&str, f64> = whole.library.songs.iter().map(|song| (song.id.as_str(), song.start_time)).collect();
    let positions = whole.choices.positions.iter().map(|(id, at)| (id.clone(), (at - starts.get(id.as_str()).unwrap_or(&0.0)).max(0.0) as u32)).collect();
    Saved {
        positions,
        songs: to_ref(whole.library.songs),
        favourites: to_ref(whole.favourites.songs),
        playlists: whole.playlists.into_iter().map(|list| Playlist { id: list.id, name: list.name, songs: to_ref(list.tracks.songs) }).collect(),
        queue: Vec::new(), // comes with the first look at what plays
        history: whole.search_history,
        plays: whole.choices.play_counts.into_iter().map(|(id, n)| (id, n as u32)).collect(),
        faces: faces(whole.choices.other.get("artistMetadata")),
        sure_faces: sure_faces(whole.choices.other.get("artistMetadata")),
        volume: (whole.settings.volume * 100.0).round() as u32,
        paper: whole.choices.theme == "Paper",
        top_bar: whole.choices.other.get("navModel").is_some_and(|nav| nav == "Top bar"),
        hide_books: whole.choices.other.get("discordHideBooks").is_none_or(|hide| hide != false),
        css: whole.choices.css_live,
        output: whole.choices.output_id,
        cache_limit: whole.choices.cache_mb as u32,
    }
}

/// Asks for something that takes a while, or that Android asks the user about
pub async fn ask<T: DeserializeOwned>(name: &str, about: impl Serialize) -> Result<T, String> {
    let answer = web::ask(name, &json!(about).to_string()).await?;
    serde_json::from_str(&answer).map_err(|e| format!("Timbre didn't understand itself: {e}"))
}

pub async fn search(query: String) -> Result<Found, String> {
    ask("search", query).await
}
pub async fn suggest(query: String) -> Vec<String> {
    ask("suggest", query).await.unwrap_or_default()
}
pub async fn discover(mood: String) -> Result<Vec<SongRef>, String> {
    let words = match mood.as_str() {
        "Chill" => "chill music",
        "Focus" => "instrumental focus music",
        "Workout" => "workout music",
        "Jazz" => "jazz music",
        "Indie" => "indie music",
        "Electronic" => "electronic music",
        _ => "popular music",
    };
    search(words.into()).await.map(|found| found.songs)
}
pub async fn related(song: SongRef) -> Result<Vec<SongRef>, String> {
    ask("related", song).await
}
pub async fn artist_page(artist: ArtistRef) -> Result<ArtistPage, String> {
    ask("artist", artist).await
}
pub async fn artist_face(artist: ArtistRef) -> Result<ArtistRef, String> {
    ask("artistFace", artist).await
}
pub async fn artist_songs(list: String) -> Result<Vec<SongRef>, String> {
    ask("artistSongs", list).await
}
pub async fn album_page(album: AlbumRef) -> Result<AlbumPage, String> {
    ask("album", album.id).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_photo_found_by_name_alone_is_shown_but_looked_up_again() {
        let known = json!({ "MAPHRA": { "artwork": "of Maphra" }, "Queen": { "artwork": "q", "sure": true }, "Nobody": { "artwork": "" } });
        assert_eq!(faces(Some(&known)).len(), 2);
        assert_eq!(sure_faces(Some(&known)).into_iter().collect::<Vec<_>>(), ["Queen"]);
        assert!(sure_faces(None).is_empty());
    }
}
