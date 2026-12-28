//! Made-up songs, and stand-ins for everything the core will do

use super::*;
use crate::web::sleep;

const OWN: [(&str, &str, &str, u32, u32, &str); 12] = [
    ("Paper Lanterns", "Marlow Finch", "Harbour Lights", 214, 1, "FLAC"),
    ("Low Tide", "Marlow Finch", "Harbour Lights", 187, 2, "FLAC"),
    ("Window Seat", "Marlow Finch", "Harbour Lights", 242, 3, "FLAC"),
    ("Salt and Static", "Marlow Finch", "Harbour Lights", 201, 4, "FLAC"),
    ("Last Ferry Home", "Marlow Finch", "Harbour Lights", 268, 5, "FLAC"),
    ("Copper Wire", "The Night Buses", "Route 38", 195, 1, "MP3"),
    ("Top Deck", "The Night Buses", "Route 38", 223, 2, "MP3"),
    ("Moss", "Ida Verne", "Understorey", 256, 1, "Opus"),
    ("Fern Season", "Ida Verne", "Understorey", 231, 2, "Opus"),
    ("Kitchen Radio", "Sol Pereira", "Sunday Kitchen", 178, 1, "FLAC"),
    ("Violet Hour", "Anneke Roe", "Dusk Studies", 305, 1, "FLAC"),
    ("Glasswing", "Teal Room", "Glasswing", 219, 1, "Opus"),
];
const BOOKS: [(&str, &str, u32); 3] = [("The Lighthouse Keeper", "E. M. Hallow", 6), ("A Field Guide to Quiet", "Jonas Birk", 8), ("Winter Orchard", "Clara Voss", 5)];
const ONLINE: [(&str, &str, &str); 18] = [
    ("Slow Orbit", "Teal Room", "Chill"),
    ("Red Kite", "The Night Buses", "Indie"),
    ("Northbound", "Anneke Roe", "Focus"),
    ("Coffee, Black", "Sol Pereira", "Jazz"),
    ("Understudy", "Ida Verne", "Chill"),
    ("Little Engines", "Marlow Finch", "Indie"),
    ("Half Moon Bay", "Teal Room", "Electronic"),
    ("Second Wind", "Anneke Roe", "Workout"),
    ("Blue Note Laundry", "Sol Pereira", "Jazz"),
    ("Escalators", "The Night Buses", "Workout"),
    ("Static Bloom", "Teal Room", "Electronic"),
    ("Desk Lamp", "Ida Verne", "Focus"),
    ("Corner Table", "Sol Pereira", "Jazz"),
    ("Night Swim", "Marlow Finch", "Chill"),
    ("Sprint Finish", "Teal Room", "Workout"),
    ("Postcards", "Marlow Finch", "Indie"),
    ("Signal Path", "Teal Room", "Electronic"),
    ("Margin Notes", "Anneke Roe", "Focus"),
];
const COVERS: [(&str, &str); 9] = [
    ("Harbour Lights", "1f6f8b"),
    ("Understorey", "3f7d4e"),
    ("Sunday Kitchen", "c46a2b"),
    ("Dusk Studies", "6b4fa3"),
    ("The Lighthouse Keeper", "8a3b3b"),
    ("Shallow Water", "2b8a8a"),
    ("Field Notes", "7a8a2b"),
    ("Side Street", "a34f7a"),
    ("Tidewater", "2b5a9e"),
];

fn cover(album: &str) -> String {
    let Some((_, colour)) = COVERS.iter().find(|(name, _)| *name == album) else { return String::new() };
    format!("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 100 100'%3E%3Crect width='100' height='100' fill='%23{colour}'/%3E%3Ccircle cx='62' cy='40' r='24' fill='%23ffffff55'/%3E%3C/svg%3E")
}

fn own(id: usize, title: String, artist: &str, album: &str, seconds: u32, track: u32, format: &str) -> Song {
    let lossless = format == "FLAC";
    Song {
        id: format!("t{id}"), title, artist: artist.into(), album: album.into(), year: "2025".into(), track, seconds, format: format.into(),
        bytes: seconds as u64 * if lossless { 110_000 } else { 32_000 }, bitrate: if lossless { 880_000 } else { 256_000 }, sample_rate: 44_100, channels: 2,
        days_since_added: id as u32, artwork: cover(album), ..Song::default()
    }
}

fn songs(count: usize) -> Vec<SongRef> {
    let make = |n: usize| {
        let (title, artist, album, seconds, track, format) = OWN[n % OWN.len()];
        let title = if n < OWN.len() { title.into() } else { format!("{title} {}", n / OWN.len() + 1) };
        Rc::new(own(n + 1, title, artist, album, seconds, track, format))
    };
    (0..count).map(make).collect()
}

fn books() -> Vec<SongRef> {
    let chapter = |book: usize, n: u32| {
        let (title, author, _) = BOOKS[book];
        let song = own(100 * (book + 1) + n as usize, format!("Chapter {n}"), author, title, 1500 + (n - 1) * 120, n, "M4B");
        Rc::new(Song { book: true, narrator: "Ruth Calder".into(), ..song })
    };
    (0..BOOKS.len()).flat_map(|book| (1..=BOOKS[book].2).map(move |n| chapter(book, n))).collect()
}

fn online() -> Vec<SongRef> {
    let make = |(n, (title, artist, _)): (usize, &(&str, &str, &str))| {
        let album = match *artist {
            "Teal Room" => "Shallow Water",
            "The Night Buses" => "Last Stop",
            "Anneke Roe" => "Field Notes",
            "Sol Pereira" => "Side Street",
            "Ida Verne" => "Soft Machines",
            _ => "Tidewater",
        };
        Rc::new(Song {
            id: format!("online{n}"), title: (*title).into(), artist: (*artist).into(), artist_id: format!("A-{artist}"), album: album.into(),
            album_id: format!("L-{album}"), seconds: 170 + (n as u32 * 37) % 120, online: true, artwork: cover(album), ..Song::default()
        })
    };
    ONLINE.iter().enumerate().map(make).collect()
}

/// `?songs=10000` in the address fills the library, to see how the screens cope. `?songs=0` empties it.
pub fn load() -> Saved {
    let count = crate::web::address_number("songs").unwrap_or(OWN.len());
    let songs = songs(count);
    let named = |titles: &[&str]| -> Vec<SongRef> { titles.iter().filter_map(|t| songs.iter().find(|s| s.title == *t).cloned()).collect() };
    let list = |id: &str, name: &str, titles: &[&str]| Playlist { id: id.into(), name: name.into(), songs: named(titles) };
    Saved {
        favourites: named(&["Paper Lanterns", "Fern Season", "Violet Hour"]),
        playlists: vec![
            list("p1", "Morning walk", &["Paper Lanterns", "Moss", "Kitchen Radio", "Glasswing"]),
            list("p2", "Late shift", &["Violet Hour", "Copper Wire", "Window Seat"]),
            list("p3", "Cooking", &["Kitchen Radio", "Top Deck"]),
        ],
        queue: named(&["Paper Lanterns", "Low Tide", "Moss", "Copper Wire", "Violet Hour", "Kitchen Radio"]),
        history: ["harbour lights", "teal room", "ida verne"].map(String::from).to_vec(),
        positions: vec![("t101".into(), 1500), ("t102".into(), 900)],
        plays: [("t1", 14), ("t8", 9), ("t11", 6), ("t3", 4)].map(|(id, n)| (id.into(), n)).to_vec(),
        faces: Default::default(),
        sure_faces: Default::default(),
        volume: 70,
        paper: false,
        top_bar: false,
        hide_books: true,
        css: String::new(),
        cache_limit: 512,
        output: String::new(),
        songs: if count == 0 { songs } else { songs.iter().cloned().chain(books()).collect() },
    }
}

fn matching(list: Vec<SongRef>, query: &str) -> Vec<SongRef> {
    let query = query.to_lowercase();
    let words: Vec<&str> = query.split_whitespace().filter(|w| *w != "music").collect();
    let mood = |s: &Song| ONLINE.iter().find(|o| s.online && o.0 == s.title).map_or("", |o| o.2);
    list.into_iter().filter(|s| words.iter().all(|w| format!("{} {} {} {}", s.title, s.artist, s.album, mood(s)).to_lowercase().contains(w))).collect()
}

fn unique(names: impl Iterator<Item = String>) -> Vec<String> {
    names.fold(Vec::new(), |mut seen, name| {
        if !seen.contains(&name) {
            seen.push(name);
        }
        seen
    })
}

fn catalogue() -> Vec<SongRef> {
    let copies = songs(OWN.len()).into_iter().map(|s| Rc::new(Song { id: format!("web-{}", s.id), online: true, format: String::new(), bytes: 0, ..(*s).clone() }));
    online().into_iter().chain(copies).collect()
}

fn albums_of(artist: &str) -> Vec<AlbumRef> {
    unique(online().iter().filter(|s| s.artist == artist).map(|s| s.album.clone()))
        .into_iter()
        .map(|title| AlbumRef { id: format!("L-{title}"), artwork: cover(&title), title, artist: artist.into(), artist_id: format!("A-{artist}"), year: "2026".into() })
        .collect()
}

fn artist_ref(name: &str) -> ArtistRef {
    ArtistRef { id: format!("A-{name}"), name: name.into(), ..ArtistRef::default() }
}

pub async fn search(query: String) -> Result<Found, String> {
    sleep(350).await;
    if query == "offline" {
        return Err("No internet connection.".into()); // a way to see this state
    }
    let mut songs = matching(catalogue(), &query);
    if songs.is_empty() && query.to_lowercase().ends_with(" music") {
        songs = online().into_iter().take(10).collect();
    }
    let artists = unique(matching(online(), &query).iter().map(|s| s.artist.clone()));
    Ok(Found { songs, albums: artists.iter().flat_map(|a| albums_of(a)).collect(), artists: artists.iter().map(|a| artist_ref(a)).collect() })
}

pub async fn suggest(query: String) -> Vec<String> {
    let songs = matching(catalogue(), &query);
    unique(songs.iter().flat_map(|s| [s.artist.to_lowercase(), s.title.to_lowercase()])).into_iter().take(5).collect()
}

/// Songs for a mood, or "All"
pub async fn discover(mood: String) -> Result<Vec<SongRef>, String> {
    sleep(400).await;
    let picks: Vec<SongRef> = online().into_iter().filter(|s| ONLINE.iter().any(|o| o.0 == s.title && o.2 == mood)).collect();
    Ok(if picks.is_empty() { online().into_iter().take(12).collect() } else { picks })
}

pub async fn related(_song: SongRef) -> Result<Vec<SongRef>, String> {
    sleep(300).await;
    Ok(online().into_iter().take(12).collect())
}

pub async fn artist_page(artist: ArtistRef) -> Result<ArtistPage, String> {
    sleep(400).await;
    let names = unique(ONLINE.iter().map(|o| o.1.to_string()));
    let at = names.iter().position(|n| *n == artist.name).ok_or("Could not load this page.")?;
    let name = &names[at];
    Ok(ArtistPage {
        id: artist.id,
        listeners: ["1.2M", "340K", "58K"][at % 3].to_string() + " monthly listeners",
        description: format!("{name} writes small, unhurried songs and records them at home. The first tapes were passed between friends, and later releases kept the same sound: close voices, old keyboards, and the odd passing train. Most songs begin as short sketches and are finished in one evening, often with the windows open. Concerts are rare, quiet and usually sold out within the day."),
        artwork: String::new(),
        songs: online().into_iter().filter(|s| s.artist == *name).collect(),
        more_songs: format!("VL{name}"),
        albums: albums_of(name),
        singles: vec![AlbumRef { id: format!("S-{name}"), title: "Demo Tape".into(), artist: name.clone(), artist_id: format!("A-{name}"), year: "2024".into(), artwork: String::new() }],
        similar: names.iter().filter(|n| *n != name).take(4).map(|n| artist_ref(n)).collect(),
        name: name.clone(),
    })
}

pub async fn artist_face(_artist: ArtistRef) -> Result<ArtistRef, String> {
    Err("There are no photos here.".into())
}

pub async fn artist_songs(_list: String) -> Result<Vec<SongRef>, String> {
    sleep(300).await;
    Ok(online().into_iter().take(12).collect())
}

pub async fn album_page(album: AlbumRef) -> Result<AlbumPage, String> {
    sleep(400).await;
    let songs: Vec<SongRef> = online().into_iter().filter(|s| s.album_id == album.id).collect();
    let first = songs.first().ok_or("Could not load this page.")?;
    let album = AlbumRef { title: first.album.clone(), artist: first.artist.clone(), artist_id: first.artist_id.clone(), year: "2026".into(), artwork: first.artwork.clone(), ..album };
    Ok(AlbumPage { album, songs })
}

/// Downloads a song, telling how far it is in percent. `None` when it was cancelled.
pub async fn download(song: SongRef, progress: impl Fn(u32) -> bool) -> Option<SongRef> {
    for step in 1..=12 {
        sleep(180).await;
        if !progress(step * 100 / 12) {
            return None;
        }
    }
    Some(Rc::new(Song {
        id: format!("saved-{}", song.id), source_id: song.id.clone(), online: false, downloaded: true, format: "Opus".into(),
        bytes: song.seconds as u64 * 32_000, bitrate: 160_000, sample_rate: 44_100, channels: 2, track: 1, days_since_added: 0, ..(*song).clone()
    }))
}

pub async fn import(book: bool, turn: usize) -> Vec<SongRef> {
    sleep(700).await;
    let make = |n: u32| {
        let song = if book {
            own(0, format!("Chapter {n}"), "Imported author", &format!("Imported book {turn}"), 1200, n, "M4B")
        } else {
            let word = ["First", "Second", "Third"][n as usize - 1];
            own(0, format!("{word} imported song"), "Imported artist", &format!("Imported album {turn}"), 160 + n * 20, n, "FLAC")
        };
        Rc::new(Song { id: format!("import-{turn}-{n}"), book, ..song })
    };
    (1..=3).map(make).collect()
}

pub fn file_of(song: &Song) -> String {
    let folder = if song.book { "Audiobooks/" } else { "" };
    let ending = if song.format.is_empty() { "mp3".into() } else { song.format.to_lowercase() };
    format!("/home/me/Music/{folder}{}/{}.{ending}", song.album, song.title)
}

pub fn sound_outputs() -> Vec<(String, String)> {
    vec![("1".into(), "Speakers".into()), ("2".into(), "Headphones".into())]
}

/// Bytes and number of songs kept for playing offline
pub fn cache() -> (u64, u32) {
    (148_000_000, 37)
}

pub fn update_status() -> String {
    "Timbre is up to date".into()
}
