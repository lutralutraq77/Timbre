//! Albums, artists and audiobooks, worked out from the songs

use super::{Song, SongRef};
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq)]
pub struct Album {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub year: String,
    pub format: String,
    pub artwork: String,
    pub days_since_added: u32,
    pub songs: Vec<SongRef>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Artist {
    pub name: String,
    pub artwork: String,
    pub songs: Vec<SongRef>,
    pub albums: Vec<Rc<Album>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Book {
    pub id: String,
    pub title: String,
    pub author: String,
    pub narrator: String,
    pub artwork: String,
    pub chapters: Vec<SongRef>,
    pub at_chapter: usize,
    pub percent: u32,
    pub minutes: u32,
    pub minutes_left: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Library {
    /// Music only, in the order it was added
    pub songs: Vec<SongRef>,
    pub albums: Vec<Rc<Album>>,
    pub artists: Vec<Rc<Artist>>,
}

pub fn album_id(song: &Song) -> String {
    format!("{}\0{}", song.artist, song.album_name())
}

fn grouped<'a>(songs: impl Iterator<Item = &'a SongRef>, key: impl Fn(&Song) -> String) -> Vec<(String, Vec<SongRef>)> {
    let mut places = HashMap::new();
    let mut groups: Vec<(String, Vec<SongRef>)> = Vec::new();
    for song in songs {
        let place = *places.entry(key(song)).or_insert_with_key(|key| {
            groups.push((key.clone(), Vec::new()));
            groups.len() - 1
        });
        groups[place].1.push(song.clone());
    }
    groups
}

fn first_artwork(songs: &[SongRef]) -> String {
    songs.iter().find(|s| !s.artwork.is_empty()).map(|s| s.artwork.clone()).unwrap_or_default()
}

fn minutes(seconds: u32) -> u32 {
    (seconds + 30) / 60
}

impl Library {
    /// `face` gives the photo of an artist by name: empty while it is being looked for. Without any, an
    /// artist gets the picture of a song.
    /// `liked` are the songs in favourites and playlists. Their artists show too, also when the song is online.
    pub fn new(all: &[SongRef], liked: &[SongRef], face: impl Fn(&str, &[SongRef]) -> Option<String>) -> Self {
        let songs: Vec<SongRef> = all.iter().filter(|s| !s.book).cloned().collect();
        let albums: Vec<Rc<Album>> = grouped(songs.iter(), album_id)
            .into_iter()
            .map(|(id, mut songs)| {
                let first = songs[0].clone();
                songs.sort_by_key(|s| s.track);
                Rc::new(Album {
                    id,
                    title: first.album_name().into(),
                    artist: first.artist.clone(),
                    year: first.year.clone(),
                    format: first.format_name().into(),
                    artwork: first_artwork(&songs),
                    days_since_added: first.days_since_added,
                    songs,
                })
            })
            .collect();
        let mut seen = std::collections::HashSet::new();
        let pool = songs.iter().chain(liked.iter().filter(|s| !s.book)).filter(|s| seen.insert(s.id.clone()));
        let mut by_artist: HashMap<&str, Vec<Rc<Album>>> = HashMap::new();
        for album in &albums {
            by_artist.entry(&album.artist).or_default().push(album.clone());
        }
        let artists = grouped(pool, |s| s.artist.clone())
            .into_iter()
            .map(|(name, songs)| {
                let albums = by_artist.remove(name.as_str()).unwrap_or_default();
                Rc::new(Artist { artwork: face(&name, &songs).unwrap_or_else(|| first_artwork(&songs)), name, songs, albums })
            })
            .collect();
        Self { songs, albums, artists }
    }

    pub fn album(&self, id: &str) -> Option<Rc<Album>> {
        self.albums.iter().find(|a| a.id == id).cloned()
    }
    pub fn artist(&self, name: &str) -> Option<Rc<Artist>> {
        self.artists.iter().find(|a| a.name == name).cloned()
    }
    /// Yours under this name. Two artists can have names that differ only in capitals, such as MAPHRA and
    /// Maphra: `id`, theirs on YouTube Music if it is known, tells them apart.
    pub fn same_artist(&self, id: &str, name: &str) -> Option<Rc<Artist>> {
        let alike = || self.artists.iter().filter(|a| a.name.to_lowercase() == name.to_lowercase());
        alike().filter(|a| a.name == name).chain(alike()).find(|a| {
            let mut ids = a.songs.iter().map(|s| s.artist_id.as_str()).filter(|id| !id.is_empty()).peekable();
            id.is_empty() || if ids.peek().is_some() { ids.any(|own| own == id) } else { a.name == name }
        }).cloned()
    }
    /// True for a song that is here, or was downloaded from this one
    pub fn owns(&self, song: &Song) -> bool {
        self.songs.iter().any(|s| s.id == song.id || s.source_id == song.id)
    }
}

impl Book {
    pub fn all(songs: &[SongRef], positions: &HashMap<String, u32>) -> Vec<Rc<Book>> {
        grouped(songs.iter().filter(|s| s.book), album_id)
            .into_iter()
            .map(|(id, mut chapters)| {
                let first = chapters[0].clone();
                chapters.sort_by_key(|c| c.track);
                let total: u32 = chapters.iter().map(|c| c.seconds).sum();
                let (mut done, mut at_chapter) = (0, 0);
                for (n, chapter) in chapters.iter().enumerate() {
                    if let Some(position) = positions.get(&chapter.id) {
                        done += chapter.seconds.min(*position);
                        // A chapter heard to its end leads to the next one, and the last one to the first
                        let heard = *position > 0 && *position + 1 >= chapter.seconds;
                        at_chapter = if heard { (n + 1) % chapters.len() } else { n };
                    }
                }
                Rc::new(Book {
                    id,
                    title: if first.album.is_empty() { first.title.clone() } else { first.album.clone() },
                    author: if first.artist.is_empty() { "Unknown author".into() } else { first.artist.clone() },
                    narrator: first.narrator.clone(),
                    artwork: first_artwork(&chapters),
                    percent: ((done * 100 + total / 2) / total.max(1)).min(100),
                    minutes: minutes(total),
                    minutes_left: minutes(total - done),
                    at_chapter,
                    chapters,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(id: &str, artist: &str, album: &str, track: u32) -> SongRef {
        Rc::new(Song { id: id.into(), title: id.into(), artist: artist.into(), album: album.into(), track, seconds: 100, ..Song::default() })
    }
    fn chapter(id: &str, track: u32, seconds: u32) -> SongRef {
        Rc::new(Song { book: true, seconds, ..(*song(id, "Author", "Book", track)).clone() })
    }

    #[test]
    fn albums_keep_their_order_and_sort_songs_by_number() {
        let library = Library::new(&[song("b", "A", "One", 2), song("c", "B", "Two", 1), song("a", "A", "One", 1), chapter("x", 1, 10)], &[], |_, _| None);
        let albums: Vec<_> = library.albums.iter().map(|a| (a.title.as_str(), a.songs.iter().map(|s| s.id.as_str()).collect::<Vec<_>>())).collect();
        assert_eq!(albums, [("One", vec!["a", "b"]), ("Two", vec!["c"])]);
        assert_eq!(library.songs.len(), 3, "chapters are not music");
    }

    #[test]
    fn an_artist_shows_a_photo_or_else_a_song() {
        let with = |artist: &str| Rc::new(Song { artwork: "song.jpg".into(), ..(*song(artist, artist, "", 1)).clone() });
        let library = Library::new(&[with("A"), with("B")], &[], |name, _| (name == "A").then(|| "photo.jpg".to_string()));
        assert_eq!(library.artists.iter().map(|a| a.artwork.as_str()).collect::<Vec<_>>(), ["photo.jpg", "song.jpg"]);
    }

    #[test]
    fn same_album_name_by_someone_else_is_another_album() {
        assert_eq!(Library::new(&[song("a", "A", "", 1), song("b", "B", "", 1)], &[], |_, _| None).albums.len(), 2);
    }

    #[test]
    fn artists_include_those_of_liked_online_songs_once() {
        let own = song("a", "A", "One", 1);
        let library = Library::new(&[own.clone()], &[own, song("web", "C", "", 1)], |_, _| None);
        let artists: Vec<_> = library.artists.iter().map(|a| (a.name.as_str(), a.songs.len(), a.albums.len())).collect();
        assert_eq!(artists, [("A", 1, 1), ("C", 1, 0)]);
    }

    #[test]
    fn artists_whose_names_differ_in_capitals_are_told_apart() {
        let by = |id: &str, artist: &str, artist_id: &str| Rc::new(Song { artist_id: artist_id.into(), ..(*song(id, artist, "", 1)).clone() });
        let library = Library::new(&[by("a", "MAPHRA", ""), by("b", "Queen", "UC-queen")], &[], |_, _| None);
        let same = |id: &str, name: &str| library.same_artist(id, name).map(|a| a.name.clone());
        assert_eq!(same("UC-other", "Maphra"), None);
        assert_eq!(same("UC-own", "MAPHRA").as_deref(), Some("MAPHRA"), "no id is known here, so the exact name counts");
        assert_eq!(same("", "maphra").as_deref(), Some("MAPHRA"));
        assert_eq!((same("UC-queen", "queen").as_deref(), same("UC-tribute", "Queen")), (Some("Queen"), None));
    }

    #[test]
    fn a_download_counts_as_owning_the_online_song() {
        let saved = Rc::new(Song { source_id: "web".into(), ..(*song("saved", "A", "", 1)).clone() });
        let library = Library::new(&[saved], &[], |_, _| None);
        assert!(library.owns(&song("web", "A", "", 1)));
        assert!(!library.owns(&song("other", "A", "", 1)));
    }

    #[test]
    fn a_book_knows_how_far_you_are() {
        let songs = [chapter("2", 2, 600), chapter("1", 1, 600)];
        let positions = HashMap::from([("1".to_string(), 600), ("2".to_string(), 300)]);
        let book = &Book::all(&songs, &positions)[0];
        assert_eq!((book.percent, book.at_chapter, book.minutes, book.minutes_left), (75, 1, 20, 5));
        assert_eq!(Book::all(&songs, &HashMap::new())[0].percent, 0);
        let at = |positions: &[(&str, u32)]| Book::all(&songs, &positions.iter().map(|(id, at)| (id.to_string(), *at)).collect())[0].at_chapter;
        assert_eq!(at(&[("1", 598)]), 0);
        assert_eq!(at(&[("1", 600)]), 1, "the next chapter follows one that was heard to its end");
        assert_eq!(at(&[("1", 600), ("2", 600)]), 0, "a finished book begins again");
    }
}
