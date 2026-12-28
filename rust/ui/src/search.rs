//! The search page

use crate::care::{Source, SourcePicker, SourceResults};
use crate::data::SongRef;
use crate::find::{behind_link, find, pieces, waits_for_enter, AlbumHit, ArtistHit, Best};
use crate::parts::*;
use crate::state::{is_link, App, Place};
use crate::web;
use dioxus::prelude::*;

const GENRES: [(&str, &str); 10] = [
    ("Pop", "#c2255c"),
    ("Hip-Hop", "#a14a00"),
    ("Indie", "#5f3dc4"),
    ("Electronic", "#0b6e99"),
    ("Rock", "#b02a2a"),
    ("Jazz", "#8a5a00"),
    ("Chill", "#23705a"),
    ("Focus", "#3b5bdb"),
    ("Workout", "#9c36b5"),
    ("Classical", "#5c5f66"),
];

#[derive(Clone, Copy, PartialEq)]
enum Show {
    All,
    Songs,
    Artists,
    Albums,
    Playlists,
}

/// Once you pick something the query counts as a real search, and the keyboard goes away
fn leave(app: App) {
    if let Some(input) = web::element("#search") {
        let _ = input.blur();
    }
    let query = app.query.peek().clone();
    app.remember(&query);
}

fn open_artist(app: App, artist: &ArtistHit) {
    leave(app);
    if artist.online {
        app.open_artist(crate::data::ArtistRef { id: artist.id.clone(), name: artist.name.clone(), artwork: artist.artwork.clone(), ..Default::default() });
    } else {
        app.go(Place::Artist(artist.id.clone()));
    }
}

fn open_album(app: App, album: &AlbumHit) {
    if album.online && album.album.id.is_empty() {
        return app.search(&format!("{} {}", album.album.title, album.album.artist));
    }
    leave(app);
    if album.online {
        app.open_album(album.album.clone());
    } else {
        app.go(Place::Album(album.album.id.clone()));
    }
}

#[component]
pub fn Search() -> Element {
    let app: App = use_context();
    let mut show = use_signal(|| Show::All);
    let results = use_memo(move || {
        let query = app.query.read();
        if is_link(query.trim()) { behind_link(&query, &app.searched.read(), &app.found.read()) } else { find(&query, &app.library.read(), &app.found.read(), &app.all_playlists()) }
    });
    let query = app.query.read().trim().to_string();
    if query.is_empty() {
        if *show.peek() != Show::All {
            show.set(Show::All);
        }
        return rsx! { Browse {} };
    }
    let source = (app.care.source)();
    if source != Source::YouTube {
        return rsx! {
            section { class: "android-search", "aria-label": "Music search",
                SourcePicker {}
                SourceResults { source, query }
            }
        };
    }
    let r = results.read();
    let link = is_link(&query);
    let has = |s: Show| match s {
        Show::All | Show::Songs => true,
        Show::Artists => !r.artists.is_empty(),
        Show::Albums => !r.albums.is_empty(),
        Show::Playlists => !r.playlists.is_empty(),
    };
    let view = Some(show()).filter(|s| has(*s)).unwrap_or(Show::All);
    let all = view == Show::All;
    let shows = |s: Show| all || view == s;
    let more = |s: Show, n: usize, limit: usize| (all && n > limit).then(|| (s, "See All".to_string()));
    let class = if all { "home-shelf" } else { "search-grid" };
    let limit = |n: usize| if all { n } else { usize::MAX };
    let suggestions = app.suggestions.read();
    let error = (app.search_error)();
    let searching = (app.searching)();
    let nothing = !link && !app.searched.read().is_empty() && !searching && error.is_empty() && r.songs.is_empty() && r.best.is_none();
    let again = query.clone();
    rsx! {
        section { class: "android-search", "aria-label": "Music search",
            if web::COMPUTER { SourcePicker {} }
            if !link {
                Scroller { class: "search-filters", small: true, label: "Show",
                    for (name , value) in [("All", Show::All), ("Songs", Show::Songs), ("Artists", Show::Artists), ("Albums", Show::Albums), ("Playlists", Show::Playlists)] {
                        if has(value) {
                            button { key: "{name}", "aria-pressed": "{view == value}", onclick: move |_| show.set(value), "{name}" }
                        }
                    }
                }
            }
            if r.songs.is_empty() && r.best.is_none() && !suggestions.is_empty() {
                div { class: "android-search-terms search-recent", "aria-label": "Search suggestions",
                    for term in suggestions.iter().take(6).cloned() {
                        div { key: "{term}",
                            button { onclick: { let term = term.clone(); move |_| app.search(&term) }, Icon { name: "search" } span { "{term}" } }
                        }
                    }
                }
            }
            div { class: "search-lead",
                if all {
                    if let Some(best) = r.best.clone() { TopResult { best } }
                }
                if shows(Show::Songs) && !r.songs.is_empty() {
                    section { class: "android-search-results", "aria-busy": "{searching}",
                        Heading { title: "Songs", action: more(Show::Songs, r.songs.len(), 4).map(|m| m.1), on_action: move |()| show.set(Show::Songs) }
                        div { class: "search-songs",
                            for (index , song) in r.songs.iter().take(limit(4)).cloned().enumerate() {
                                FoundSong { key: "{song.id}", song, owned: index < r.own, words: r.words.clone() }
                            }
                        }
                    }
                }
            }
            if shows(Show::Artists) && !r.artists.is_empty() {
                section {
                    Heading { title: "Artists", action: more(Show::Artists, r.artists.len(), 6).map(|m| m.1), on_action: move |()| show.set(Show::Artists) }
                    Scroller { class,
                        for artist in r.artists.iter().take(limit(6)).cloned() {
                            button { class: "home-artist", key: "{artist.id}{artist.name}", onclick: { let artist = artist.clone(); move |_| open_artist(app, &artist) },
                                Artwork { src: "{artist.artwork}", round: true }
                                strong { "{artist.name}" }
                            }
                        }
                    }
                }
            }
            if shows(Show::Albums) && !r.albums.is_empty() {
                section { class: "android-search-collections",
                    Heading { title: "Albums", action: more(Show::Albums, r.albums.len(), 6).map(|m| m.1), on_action: move |()| show.set(Show::Albums) }
                    Scroller { class,
                        for hit in r.albums.iter().take(limit(6)).cloned() {
                            button { class: "search-card", key: "{hit.album.title}{hit.album.artist}", onclick: { let hit = hit.clone(); move |_| open_album(app, &hit) },
                                Artwork { src: "{hit.album.artwork}" }
                                strong { "{hit.album.title}" }
                                small { "{hit.album.artist}" }
                            }
                        }
                    }
                }
            }
            if shows(Show::Playlists) && !r.playlists.is_empty() {
                section {
                    Heading { title: "Playlists", action: more(Show::Playlists, r.playlists.len(), 6).map(|m| m.1), on_action: move |()| show.set(Show::Playlists) }
                    Scroller { class,
                        for list in r.playlists.iter().cloned() {
                            button { class: "search-card", key: "{list.id}",
                                onclick: {
                                    let id = list.id.clone();
                                    move |_| {
                                        leave(app);
                                        app.go(Place::Playlist(id.clone()));
                                    }
                                },
                                Artwork { src: list.songs.first().map(|s| s.artwork.clone()).unwrap_or_default() }
                                strong { "{list.name}" }
                                small { {count(list.songs.len(), "song")} }
                            }
                        }
                    }
                }
            }
            div { class: "android-search-status", role: "status", "aria-live": "polite",
                if searching {
                    "Searching…"
                } else if !error.is_empty() {
                    span { "{error}" }
                    button { onclick: move |_| app.search(&again), "Retry" }
                } else if link && waits_for_enter(&query, &app.searched.read()) {
                    "Press Enter to open the link"
                } else if query.chars().count() == 1 {
                    "Keep typing"
                }
            }
            if nothing {
                div { class: "status-page",
                    Icon { name: "search" }
                    h1 { class: "title-1", "No Results" }
                    p { "Check the spelling, or try fewer words." }
                }
            }
        }
    }
}

#[component]
fn Browse() -> Element {
    let mut app: App = use_context();
    let history = app.history.read();
    rsx! {
        section { class: "android-search", "aria-label": "Music search",
            if web::COMPUTER { SourcePicker {} }
            if !history.is_empty() {
                Heading { title: "Recent", action: "Clear".to_string(), on_action: move |()| app.history.write().clear() }
                div { class: "android-search-terms search-recent", "aria-label": "Recent searches",
                    for term in history.iter().take(6).cloned() {
                        div { key: "{term}",
                            button { onclick: { let term = term.clone(); move |_| app.search(&term) }, Icon { name: "clock-history" } span { "{term}" } }
                            button { class: "search-forget", "aria-label": "Remove {term}", title: "Remove", onclick: move |_| app.history.write().retain(|t| *t != term), Icon { name: "x-lg" } }
                        }
                    }
                }
            }
            Heading { title: "Browse" }
            div { class: "search-browse",
                for (name , colour) in GENRES {
                    button { key: "{name}", style: "background: {colour};", onclick: move |_| app.search(&format!("{name} music")),
                        span { "{name}" }
                        i { class: "bi bi-music-note-beamed", "aria-hidden": "true" }
                    }
                }
            }
        }
    }
}

#[component]
fn FoundSong(song: SongRef, owned: bool, words: Vec<String>) -> Element {
    let app: App = use_context();
    let title = rsx! {
        for (index , (text , hit)) in pieces(&song.title, &words).into_iter().enumerate() {
            if hit { mark { key: "{index}", "{text}" } } else { "{text}" }
        }
    };
    let played = song.clone();
    rsx! {
        SongRow { title, owned, song,
            on_play: move |()| {
                leave(app);
                app.play(vec![played.clone()], 0);
            }
        }
    }
}

#[component]
fn TopResult(best: Best) -> Element {
    let app: App = use_context();
    let (name, label, artwork, songs) = match &best {
        Best::Artist(a) => (a.name.clone(), "Artist".to_string(), a.artwork.clone(), a.songs.clone()),
        Best::Album(a) => (a.album.title.clone(), format!("Album · {}", a.album.artist), a.album.artwork.clone(), a.songs.clone()),
        Best::Playlist(p) => (p.name.clone(), "Playlist".into(), p.songs.first().map(|s| s.artwork.clone()).unwrap_or_default(), p.songs.clone()),
        Best::Song(s) => (s.title.clone(), format!("Song · {}", s.artist), s.artwork.clone(), vec![s.clone()]),
    };
    let round = matches!(best, Best::Artist(_));
    let open = move |_| match &best {
        Best::Artist(artist) => open_artist(app, artist),
        Best::Album(album) => open_album(app, album),
        Best::Playlist(list) => {
            leave(app);
            app.go(Place::Playlist(list.id.clone()));
        }
        Best::Song(song) => {
            leave(app);
            app.play(vec![song.clone()], 0);
        }
    };
    rsx! {
        section { class: "search-top",
            h2 { "Top Result" }
            div { class: "search-top-card",
                button { class: "search-top-open", onclick: open,
                    Artwork { src: artwork, round }
                    span {
                        strong { "{name}" }
                        small { "{label}" }
                    }
                }
                if !songs.is_empty() {
                    button { class: "btn circular suggested", title: "Play", "aria-label": "Play {name}",
                        onclick: move |_| {
                            leave(app);
                            app.play(songs.clone(), 0);
                        },
                        Icon { name: "play-fill" }
                    }
                }
            }
        }
    }
}
