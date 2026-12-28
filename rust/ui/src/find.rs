//! What the search page shows for a query. Songs of your own come first, and online songs you already
//! have are left out.

use crate::data::{AlbumRef, Found, Library, Playlist, SongRef};
use std::collections::HashSet;

#[derive(Clone, Debug, PartialEq)]
pub struct ArtistHit {
    pub id: String,
    pub name: String,
    pub artwork: String,
    pub online: bool,
    pub songs: Vec<SongRef>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AlbumHit {
    pub album: AlbumRef,
    pub online: bool,
    pub songs: Vec<SongRef>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Best {
    Artist(ArtistHit),
    Album(AlbumHit),
    Playlist(Playlist),
    Song(SongRef),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Results {
    pub words: Vec<String>,
    pub songs: Vec<SongRef>,
    /// How many of `songs`, at the start, are your own
    pub own: usize,
    pub artists: Vec<ArtistHit>,
    pub albums: Vec<AlbumHit>,
    pub playlists: Vec<Playlist>,
    pub best: Option<Best>,
}

/// How well a name fits: 4 the same, 3 starts with it, 2 a word starts with it, 1 has it somewhere
fn closeness(text: &str, query: &str) -> u32 {
    let text = text.to_lowercase();
    if text == query {
        4
    } else if text.starts_with(query) {
        3
    } else if text.contains(&format!(" {query}")) {
        2
    } else {
        text.contains(query) as u32
    }
}

pub fn find(query: &str, library: &Library, found: &Found, playlists: &[Playlist]) -> Results {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Results::default();
    }
    let words: Vec<String> = query.split_whitespace().map(String::from).collect();
    let has = |text: String| {
        let text = text.to_lowercase();
        words.iter().all(|w| text.contains(w))
    };
    let name = |s: &SongRef| (s.title.to_lowercase(), s.artist.to_lowercase());

    let mut songs: Vec<SongRef> = library.songs.iter().filter(|s| has(format!("{} {} {}", s.title, s.artist, s.album))).cloned().collect();
    songs.sort_by_key(|s| std::cmp::Reverse(closeness(&s.title, &query)));
    let own = songs.len();
    let owned: HashSet<_> = songs.iter().map(name).collect();
    songs.extend(found.songs.iter().filter(|s| !owned.contains(&name(s))).cloned());
    let web = &songs[own..];

    // Artists whose name matches, or who made one of the songs found
    let makers: HashSet<&str> = web.iter().map(|s| s.artist_id.as_str()).filter(|id| !id.is_empty()).collect();
    let mut seen: HashSet<String> = HashSet::new();
    let online_artist = |id: &str, name: &str, artwork: &str| ArtistHit {
        id: id.into(), name: name.into(), artwork: artwork.into(), online: true,
        songs: songs.iter().filter(|s| if id.is_empty() || s.artist_id.is_empty() { s.artist == name } else { s.artist_id == id }).cloned().collect(),
    };
    let mut artists: Vec<ArtistHit> = library.artists.iter().filter(|a| has(a.name.clone()))
        .map(|a| ArtistHit { id: a.name.clone(), name: a.name.clone(), artwork: a.artwork.clone(), online: false, songs: a.songs.clone() })
        .collect();
    let mut found_makers = HashSet::new();
    let named = found.artists.iter().filter(|a| has(a.name.clone()) || makers.contains(a.id.as_str())).map(|a| (a.id.as_str(), a.name.as_str(), a.artwork.as_str()));
    let from_songs = web.iter().filter(|s| has(s.artist.clone())).map(|s| (s.artist_id.as_str(), s.artist.as_str(), s.artwork.as_str()));
    for (id, name, artwork) in named.chain(from_songs) {
        let lower = name.to_lowercase();
        // By their id where there is one: Maphra is someone else than MAPHRA
        let known = library.same_artist(id, name).is_some() || seen.contains(if id.is_empty() { lower.as_str() } else { id });
        if !name.is_empty() && !known {
            seen.extend([lower, id.to_string()]);
            found_makers.insert(id);
            artists.push(online_artist(id, name, artwork));
        }
    }

    let mut albums: Vec<AlbumHit> = library.albums.iter().filter(|a| has(format!("{} {}", a.title, a.artist)))
        .map(|a| AlbumHit {
            album: AlbumRef { id: a.id.clone(), title: a.title.clone(), artist: a.artist.clone(), year: a.year.clone(), artwork: a.artwork.clone(), ..AlbumRef::default() },
            online: false,
            songs: a.songs.clone(),
        })
        .collect();
    let titles: HashSet<String> = albums.iter().map(|a| a.album.title.to_lowercase()).collect();
    let mut seen = HashSet::new();
    let named = found.albums.iter().filter(|a| has(format!("{} {}", a.title, a.artist)) || found_makers.contains(a.artist_id.as_str())).cloned();
    let from_songs = web.iter().filter(|s| !s.album.is_empty() && has(format!("{} {}", s.album, s.artist))).map(|s| AlbumRef {
        id: s.album_id.clone(), title: s.album.clone(), artist: s.artist.clone(), artist_id: s.artist_id.clone(), year: String::new(), artwork: s.artwork.clone(),
    });
    for album in named.chain(from_songs) {
        let title = album.title.to_lowercase();
        if !titles.contains(&title) && seen.insert((title, album.artist.to_lowercase())) {
            albums.push(AlbumHit { online: true, songs: songs.iter().filter(|s| s.album == album.title).cloned().collect(), album });
        }
    }

    let playlists: Vec<Playlist> = playlists.iter().filter(|p| has(p.name.clone())).cloned().collect();
    // On a tie, artists come before albums, playlists and songs
    let best = [
        artists.first().map(|a| (closeness(&a.name, &query) * 10 + 3, Best::Artist(a.clone()))),
        albums.first().map(|a| (closeness(&a.album.title, &query) * 10 + 2, Best::Album(a.clone()))),
        playlists.first().map(|p| (closeness(&p.name, &query) * 10 + 1, Best::Playlist(p.clone()))),
        songs.first().map(|s| (closeness(&s.title, &query) * 10, Best::Song(s.clone()))),
    ]
    .into_iter()
    .flatten()
    .max_by_key(|(score, _)| *score)
    .map(|(_, best)| best);
    Results { words, own, artists, albums, playlists, best, songs }
}

/// Is this a link that still has to be opened?
pub fn waits_for_enter(link: &str, searched: &str) -> bool {
    link.trim() != searched
}

/// What a link led to, once it was opened
pub fn behind_link(link: &str, searched: &str, found: &Found) -> Results {
    if waits_for_enter(link, searched) {
        return Results::default();
    }
    Results { songs: found.songs.clone(), best: found.songs.first().cloned().map(Best::Song), ..Results::default() }
}

/// Cuts a title into pieces, telling which ones match a word of the query
pub fn pieces(text: &str, words: &[String]) -> Vec<(String, bool)> {
    let chars: Vec<char> = text.chars().collect();
    let lower: Vec<char> = chars.iter().map(|c| c.to_lowercase().next().unwrap_or(*c)).collect();
    let words: Vec<Vec<char>> = words.iter().map(|w| w.chars().collect()).collect();
    let (mut out, mut plain, mut at) = (Vec::new(), String::new(), 0);
    while at < chars.len() {
        match words.iter().find(|w| !w.is_empty() && lower[at..].starts_with(w)) {
            Some(word) => {
                if !plain.is_empty() {
                    out.push((std::mem::take(&mut plain), false));
                }
                out.push((chars[at..at + word.len()].iter().collect(), true));
                at += word.len();
            }
            None => {
                plain.push(chars[at]);
                at += 1;
            }
        }
    }
    if !plain.is_empty() {
        out.push((plain, false));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{ArtistRef, Song};
    use std::rc::Rc;

    fn song(id: &str, title: &str, artist: &str, album: &str, online: bool) -> SongRef {
        let artist_id = if online { format!("A-{artist}") } else { String::new() };
        Rc::new(Song { id: id.into(), title: title.into(), artist: artist.into(), album: album.into(), artist_id, online, ..Song::default() })
    }
    fn library() -> Library {
        Library::new(&[song("1", "Low Tide", "Finch", "Harbour", false), song("2", "Tide", "Roe", "Dusk", false)], &[], |_, _| None)
    }

    #[test]
    fn own_songs_first_and_no_doubles() {
        let found = Found { songs: vec![song("w1", "low tide", "FINCH", "Harbour", true), song("w2", "Tide Pool", "Kay", "Sea", true)], ..Found::default() };
        let results = find("tide", &library(), &found, &[]);
        assert_eq!(results.songs.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), ["2", "1", "w2"]);
        assert_eq!(results.own, 2);
        assert_eq!(results.best, Some(Best::Song(results.songs[0].clone())));
    }

    #[test]
    fn finds_online_artists_by_name_and_by_their_songs_but_not_your_own_again() {
        let artist = |name: &str| ArtistRef { id: format!("A-{name}"), name: name.into(), ..ArtistRef::default() };
        let found = Found { songs: vec![song("w", "Tide Pool", "Kay", "Sea", true)], artists: vec![artist("Kay"), artist("Roe"), artist("Nobody")], albums: vec![] };
        let names = |q: &str| find(q, &library(), &found, &[]).artists.iter().map(|a| (a.name.clone(), a.online)).collect::<Vec<_>>();
        assert_eq!(names("tide"), [("Kay".to_string(), true)]);
        assert_eq!(names("roe"), [("Roe".to_string(), false), ("Kay".to_string(), true)]);
    }

    #[test]
    fn an_artist_whose_name_differs_only_in_capitals_is_found_too() {
        let library = Library::new(&[song("1", "Low Tide", "MAPHRA", "", false)], &[], |_, _| None);
        let artist = |id: &str, name: &str| ArtistRef { id: id.into(), name: name.into(), ..ArtistRef::default() };
        let found = Found { artists: vec![artist("UC1", "Maphra"), artist("UC2", "MAPHRA"), artist("UC1", "Maphra")], ..Found::default() };
        let names = |library: &Library| find("maphra", library, &found, &[]).artists.iter().map(|a| (a.name.clone(), a.online)).collect::<Vec<_>>();
        assert_eq!(names(&library), [("MAPHRA".to_string(), false), ("Maphra".to_string(), true)]);
        assert_eq!(names(&Library::default()), [("Maphra".to_string(), true), ("MAPHRA".to_string(), true)]);
    }

    #[test]
    fn an_exact_name_is_the_best_result() {
        let list = Playlist { id: "p".into(), name: "Harbour walk".into(), songs: vec![] };
        assert!(matches!(find("harbour", &library(), &Found::default(), &[list.clone()]).best, Some(Best::Album(a)) if a.album.title == "Harbour"));
        assert!(matches!(find("harbour walk", &library(), &Found::default(), &[list]).best, Some(Best::Playlist(_))));
        assert_eq!(find("  ", &library(), &Found::default(), &[]), Results::default());
    }

    #[test]
    fn marks_the_words_in_any_case() {
        let words = ["ti".to_string(), "é".to_string()];
        let shown: Vec<_> = pieces("Low TiDE É", &words);
        assert_eq!(shown, [("Low ".into(), false), ("Ti".into(), true), ("DE ".into(), false), ("É".into(), true)]);
        assert_eq!(pieces("Low", &[]), [("Low".to_string(), false)]);
    }

    #[test]
    fn a_link_shows_its_song_only_once_it_was_opened() {
        let found = Found { songs: vec![song("w1", "Somewhere", "Kay", "Sea", true)], ..Found::default() };
        let opened = behind_link(" https://youtu.be/w1", "https://youtu.be/w1", &found);
        assert_eq!((opened.songs.len(), opened.own, opened.best), (1, 0, Some(Best::Song(found.songs[0].clone()))));
        assert_eq!(behind_link("https://youtu.be/w2", "https://youtu.be/w1", &found), Results::default());
        assert!(waits_for_enter("https://youtu.be/w2", "https://youtu.be/w1") && !waits_for_enter("https://youtu.be/w1 ", "https://youtu.be/w1"));
    }
}
