//! Throwaway: Timbre's Downloads, Playlists and Search written in Rust, with the present app's own
//! CSS, and made-up songs. See ../README.md.

use dioxus::prelude::*;
use std::rc::Rc;

#[derive(Clone, PartialEq)]
struct Song {
    id: u32,
    title: String,
    artist: String,
    album: String,
    seconds: u32,
    format: &'static str,
    own: bool,
}

const OWN: [(&str, &str, &str, u32, &str); 12] = [
    ("Paper Lanterns", "Marlow Finch", "Harbour Lights", 214, "FLAC"),
    ("Low Tide", "Marlow Finch", "Harbour Lights", 187, "FLAC"),
    ("Window Seat", "Marlow Finch", "Harbour Lights", 242, "FLAC"),
    ("Salt and Static", "Marlow Finch", "Harbour Lights", 201, "FLAC"),
    ("Last Ferry Home", "Marlow Finch", "Harbour Lights", 268, "FLAC"),
    ("Copper Wire", "The Night Buses", "Route 38", 195, "MP3"),
    ("Top Deck", "The Night Buses", "Route 38", 223, "MP3"),
    ("Moss", "Ida Verne", "Understorey", 256, "Opus"),
    ("Fern Season", "Ida Verne", "Understorey", 231, "Opus"),
    ("Kitchen Radio", "Sol Pereira", "Sunday Kitchen", 178, "FLAC"),
    ("Violet Hour", "Anneke Roe", "Dusk Studies", 305, "FLAC"),
    ("Glasswing", "Teal Room", "Glasswing", 219, "Opus"),
];
const ONLINE: [(&str, &str, &str, u32); 6] = [
    ("Slow Orbit", "Teal Room", "Shallow Water", 170),
    ("Red Kite", "The Night Buses", "Last Stop", 187),
    ("Half Moon Bay", "Teal Room", "Shallow Water", 272),
    ("Second Wind", "Anneke Roe", "Field Notes", 201),
    ("Static Bloom", "Teal Room", "Shallow Water", 180),
    ("Night Swim", "Marlow Finch", "Tidewater", 221),
];
const PLAYLISTS: [(&str, u32); 4] = [("Favourites", 3), ("Morning walk", 4), ("Late shift", 3), ("Cooking", 2)];
const GENRES: [(&str, &str); 10] = [
    ("Pop", "#c2255c"), ("Hip-Hop", "#a14a00"), ("Indie", "#5f3dc4"), ("Electronic", "#0b6e99"), ("Rock", "#b02a2a"),
    ("Jazz", "#8a5a00"), ("Chill", "#23705a"), ("Focus", "#3b5bdb"), ("Workout", "#9c36b5"), ("Classical", "#5c5f66"),
];
const MAINLIB: &str = include_str!("../../../themes/mainlib.css");
const WINDOW: usize = 400;

fn songs(count: usize) -> Vec<Song> {
    (0..count)
        .map(|n| {
            let (title, artist, album, seconds, format) = OWN[n % OWN.len()];
            let title = if n < OWN.len() { title.into() } else { format!("{title} {}", n / OWN.len() + 1) };
            Song { id: n as u32, title, artist: artist.into(), album: album.into(), seconds, format, own: true }
        })
        .collect()
}

fn online() -> Vec<Song> {
    let make = |(n, (title, artist, album, seconds)): (usize, &(&str, &str, &str, u32))| Song {
        id: 1_000_000 + n as u32, title: (*title).into(), artist: (*artist).into(), album: (*album).into(), seconds: *seconds, format: "", own: false,
    };
    ONLINE.iter().enumerate().map(make).collect()
}

fn time(seconds: u32) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

#[derive(Clone, Copy, PartialEq)]
enum View {
    Downloads,
    Playlists,
    Search,
}

#[derive(Clone, Copy)]
struct App {
    view: Signal<View>,
    library: Signal<Rc<Vec<Song>>>,
    now: Signal<Song>,
    playing: Signal<bool>,
    query: Signal<String>,
    menu: Signal<bool>,
    own_css: Signal<bool>,
    window: Signal<usize>,
}

impl App {
    fn play(mut self, song: Song) {
        self.now.set(song);
        self.playing.set(true);
    }
}

fn main() {
    launch(Timbre);
}

#[component]
fn Timbre() -> Element {
    let app = use_context_provider(|| {
        let library = songs(OWN.len());
        App {
            view: Signal::new(View::Downloads),
            now: Signal::new(library[0].clone()),
            library: Signal::new(Rc::new(library)),
            playing: Signal::new(false),
            query: Signal::new(String::new()),
            menu: Signal::new(false),
            own_css: Signal::new(false),
            window: Signal::new(WINDOW),
        }
    });
    let searching = (app.view)() == View::Search;
    rsx! {
        if (app.own_css)() {
            style { {MAINLIB} }
        }
        div { id: "shell", "data-theme": "Dark", "data-narrow": "1", "data-nav": "side", "data-phone-header": "1",
            div { class: "shell-body",
                div { class: "content-column",
                    Header { searching }
                    div { class: "music-content",
                        if !searching { Sections {} }
                        main { class: "view",
                            match (app.view)() {
                                View::Downloads => rsx! { Downloads {} },
                                View::Playlists => rsx! { Playlists {} },
                                View::Search => rsx! { Search {} },
                            }
                        }
                    }
                }
            }
            PlayerBar {}
            Tabs { searching }
        }
    }
}

#[component]
fn Icon(name: &'static str) -> Element {
    rsx! { i { class: "bi bi-{name}" } }
}

#[component]
fn Header(searching: bool) -> Element {
    let mut app: App = use_context();
    rsx! {
        header { class: "headerbar content-header",
            div { class: "headerbar-start",
                if !searching {
                    span { class: "brand",
                        svg { view_box: "0 0 256 256", "aria-hidden": "true",
                            defs {
                                linearGradient { id: "tone", x1: "0", y1: "0", x2: "1", y2: "1",
                                    stop { offset: "0", stop_color: "#18a0ff" }
                                    stop { offset: "1", stop_color: "#5b3df5" }
                                }
                            }
                            rect { width: "256", height: "256", rx: "58", fill: "url(#tone)" }
                            path { d: "M48 73v18M88 73v44M128 73v110M168 73v44M208 73v18", fill: "none", stroke: "#fff", stroke_width: "28", stroke_linecap: "round" }
                        }
                        "Timbre"
                    }
                }
            }
            div { class: "headerbar-center",
                if searching {
                    div { class: "search-entry",
                        Icon { name: "search" }
                        input {
                            id: "search", r#type: "search", role: "searchbox", placeholder: "Search or paste a link", "aria-label": "Search music",
                            spellcheck: "false", "enterkeyhint": "search", autocomplete: "off", value: "{app.query}",
                            oninput: move |event| app.query.set(event.value()),
                        }
                        button { class: "search-clear", title: "Clear search", "aria-label": "Clear search",
                            style: if app.query.read().is_empty() { "visibility: hidden" } else { "visibility: visible" },
                            onclick: move |_| app.query.set(String::new()),
                            Icon { name: "x-lg" }
                        }
                    }
                }
            }
            div { class: "headerbar-end",
                if !searching {
                    button { class: "btn flat icon", title: "Search", "aria-label": "Search", onclick: move |_| app.view.set(View::Search), Icon { name: "search" } }
                }
                div { class: "popover-anchor",
                    button { class: "btn flat icon", title: "Main menu", "aria-label": "Main menu", "aria-haspopup": "menu", "aria-expanded": "{app.menu}",
                        onclick: move |_| app.menu.toggle(),
                        Icon { name: "list" }
                    }
                    if (app.menu)() { Menu {} }
                }
            }
        }
    }
}

/// Only for the test: 10,000 songs, and the Mainlib theme as your own CSS
#[component]
fn Menu() -> Element {
    let mut app: App = use_context();
    let many = app.library.read().len() > OWN.len();
    rsx! {
        div { class: "popover menu end", role: "menu",
            button { class: "menu-item", role: "menuitem",
                onclick: move |_| {
                    app.library.set(Rc::new(songs(if many { OWN.len() } else { 10_000 })));
                    app.window.set(WINDOW);
                    app.menu.set(false);
                },
                span { if many { "Back to 12 songs" } else { "Fill with 10,000 songs" } }
            }
            button { class: "menu-item", role: "menuitem",
                onclick: move |_| {
                    app.own_css.toggle();
                    app.menu.set(false);
                },
                span { if (app.own_css)() { "Without the Mainlib CSS" } else { "With the Mainlib CSS" } }
            }
        }
    }
}

#[component]
fn Sections() -> Element {
    let mut app: App = use_context();
    rsx! {
        nav { class: "music-section-tabs", "aria-label": "Music sections",
            div { class: "toggle-group",
                for (label , view) in [("Home", None), ("Downloads", Some(View::Downloads)), ("Playlists", Some(View::Playlists)), ("Artists", None)] {
                    button { key: "{label}", "aria-pressed": "{view == Some((app.view)())}",
                        "aria-current": if view == Some((app.view)()) { "page" },
                        onclick: move |_| {
                            if let Some(view) = view {
                                app.view.set(view);
                            }
                        },
                        "{label}"
                    }
                }
            }
        }
    }
}

#[component]
fn Downloads() -> Element {
    let mut app: App = use_context();
    let library = app.library.read().clone();
    let left = library.len().saturating_sub((app.window)());
    rsx! {
        section { "data-screen-label": "Music", class: "page wide-page",
            div { class: "page-toolbar",
                span { class: "dim-label", "{library.len()} songs saved on this device" }
            }
            div { class: "boxed-list track-list",
                for (index , song) in library.iter().take((app.window)()).enumerate() {
                    TrackRow { key: "{song.id}", number: index + 1, song: song.clone(), current: song.id == app.now.read().id }
                }
            }
            if left > 0 {
                div { class: "list-footer",
                    button { class: "btn", onclick: move |_| app.window += WINDOW, "Show {left.min(WINDOW)} more of {left} remaining" }
                }
            }
        }
    }
}

#[component]
fn TrackRow(number: usize, song: Song, current: bool) -> Element {
    let app: App = use_context();
    let picked = song.clone();
    rsx! {
        div { class: "row track-row activatable", "data-current": "{current}", onclick: move |_| app.play(picked.clone()),
            span { class: "track-num", "{number}" }
            span { class: "row-text",
                span { class: "row-title", "{song.title}" }
                span { class: "row-subtitle", "{song.artist}" }
            }
            span { class: "track-album", "{song.album}" }
            span { class: "track-fmt", "{song.format}" }
            span { class: "track-dur", {time(song.seconds)} }
            button { class: "btn flat icon", title: "More", "aria-label": "More", "aria-expanded": "false", onclick: |event| event.stop_propagation(), Icon { name: "three-dots" } }
        }
    }
}

#[component]
fn Playlists() -> Element {
    let app: App = use_context();
    let library = app.library.read().clone();
    let mut albums: Vec<Song> = Vec::new();
    for song in library.iter() {
        if !albums.iter().any(|a| a.album == song.album) {
            albums.push(song.clone());
        }
    }
    let playing = app.now.read().album.clone();
    rsx! {
        section { class: "playlist-library page", "aria-label": "Playlists",
            div { class: "page-heading",
                h1 { class: "title-2", "Playlists" }
                button { class: "btn", Icon { name: "plus-lg" } "New Playlist…" }
            }
            div { class: "boxed-list playlist-library-list",
                for (index , (name , count)) in PLAYLISTS.into_iter().enumerate() {
                    button { class: "row activatable", key: "{name}",
                        i { class: if index == 0 { "bi bi-heart-fill row-icon" } else { "bi bi-music-note-list row-icon" } }
                        span { class: "row-text",
                            span { class: "row-title", "{name}" }
                            span { class: "row-subtitle", "{count} songs" }
                        }
                        i { class: "bi bi-chevron-right dim-label" }
                    }
                }
            }
        }
        section { "data-screen-label": "Music", class: "page wide-page",
            div { class: "page-toolbar",
                h2 { class: "title-2", id: "library-albums", "Albums" }
                div { class: "toggle-group small", role: "group", "aria-label": "Sort by",
                    for label in ["Recent", "Title", "Artist"] {
                        button { key: "{label}", "aria-pressed": "{label == \"Recent\"}", "{label}" }
                    }
                }
            }
            div { class: "album-grid",
                for first in albums {
                    div { class: "album-card", key: "{first.album}", "data-current": "{first.album == playing}",
                        div { class: "cover",
                            Icon { name: "music-note-beamed" }
                            button { class: "btn circular suggested cover-action", title: "Play", "aria-label": "Play album",
                                onclick: { let first = first.clone(); move |_| app.play(first.clone()) },
                                Icon { name: "play-fill" }
                            }
                        }
                        div { class: "card-title", "{first.album}" }
                        div { class: "card-subtitle", "{first.artist} · 2025" }
                    }
                }
            }
        }
    }
}

#[component]
fn Search() -> Element {
    let mut app: App = use_context();
    let query = app.query.read().trim().to_lowercase();
    if query.is_empty() {
        return rsx! {
            section { class: "android-search", "aria-label": "Music search",
                div { class: "search-heading", h2 { "Browse" } }
                div { class: "search-browse",
                    for (name , color) in GENRES {
                        button { key: "{name}", style: "background: {color}", onclick: move |_| app.query.set(name.into()),
                            span { "{name}" }
                            i { class: "bi bi-music-note-beamed", "aria-hidden": "true" }
                        }
                    }
                }
            }
        };
    }
    let words: Vec<&str> = query.split_whitespace().collect();
    let fits = |text: &str| { let text = text.to_lowercase(); words.iter().all(|word| text.contains(word)) };
    let library = app.library.read().clone();
    let web = online();
    let found: Vec<&Song> = library.iter().chain(&web).filter(|s| fits(&format!("{} {} {}", s.title, s.artist, s.album))).collect();
    let mut artists: Vec<&Song> = Vec::new();
    for song in &found {
        if fits(&song.artist) && !artists.iter().any(|a| a.artist == song.artist) {
            artists.push(song);
        }
    }
    let current = app.now.read().id;
    rsx! {
        section { class: "android-search", "aria-label": "Music search",
            div { class: "search-lead",
                if let Some(best) = artists.first().map(|s| (*s).clone()) {
                    section { class: "search-top",
                        h2 { "Top Result" }
                        div { class: "search-top-card",
                            button { class: "search-top-open",
                                span { class: "home-art round", Icon { name: "person" } }
                                span { strong { "{best.artist}" } small { "Artist" } }
                            }
                            button { class: "btn circular suggested", title: "Play", "aria-label": "Play {best.artist}", onclick: move |_| app.play(best.clone()), Icon { name: "play-fill" } }
                        }
                    }
                }
                if !found.is_empty() {
                    section { class: "android-search-results", "aria-busy": "false",
                        div { class: "search-heading",
                            h2 { "Songs" }
                            if found.len() > 4 { button { "See All" } }
                        }
                        div { class: "search-songs",
                            for song in found.iter().take(4).map(|s| (*s).clone()) {
                                div { class: "android-search-row", key: "{song.id}", "data-current": "{song.id == current}",
                                    button { class: "android-search-play", onclick: { let song = song.clone(); move |_| app.play(song.clone()) },
                                        span { class: "home-art", Icon { name: "music-note-beamed" } }
                                        span {
                                            strong { "{song.title}" }
                                            small {
                                                if song.own { i { class: "bi bi-check-circle-fill", title: "In your library", "aria-label": "In your library" } }
                                                "{song.artist} · {song.album}"
                                            }
                                        }
                                    }
                                    span { class: "search-time", {time(song.seconds)} }
                                    button { class: "android-search-actions", "aria-label": "Song actions: {song.title}", Icon { name: "three-dots" } }
                                }
                            }
                        }
                    }
                }
            }
            if !artists.is_empty() {
                section {
                    div { class: "search-heading", h2 { "Artists" } }
                    div { class: "scroller",
                        div { class: "scroller-row home-shelf",
                            for song in artists {
                                button { class: "home-artist", key: "{song.artist}",
                                    span { class: "home-art round", Icon { name: "person" } }
                                    strong { "{song.artist}" }
                                }
                            }
                        }
                    }
                }
            }
            if found.is_empty() {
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
fn PlayerBar() -> Element {
    let mut app: App = use_context();
    let now = app.now.read().clone();
    let playing = (app.playing)();
    rsx! {
        footer { "data-bar": "1", class: "player-bar",
            div { class: "player-track",
                div { class: "player-art", Icon { name: "music-note-beamed" } }
                button { class: "player-text", title: "Now playing", "aria-label": "Open now playing",
                    span { class: "player-title", "{now.title}" }
                    span { class: "player-subtitle", "{now.artist} — {now.album}" }
                }
                button { class: "btn flat icon", title: "Favourite", "aria-label": "Favourite", "aria-pressed": "true", "data-active": "true", Icon { name: "heart-fill" } }
                div { class: "mobile-sleep",
                    button { class: "mobile-sleep-toggle", "aria-label": "Sleep timer", title: "Sleep timer", "data-active": "false", "aria-expanded": "false",
                        Icon { name: "moon" }
                        span { class: "mobile-sleep-label", " Sleep timer" }
                    }
                }
            }
            div { "data-transport": "1", class: "player-transport",
                div { class: "transport-buttons",
                    button { class: "btn flat icon", title: "Previous", "aria-label": "Previous", Icon { name: "skip-start-fill" } }
                    button { class: "btn circular suggested play-button", title: "Play/pause", "aria-label": if playing { "Pause" } else { "Play" }, onclick: move |_| app.playing.toggle(),
                        i { class: if playing { "bi bi-pause-fill" } else { "bi bi-play-fill" } }
                    }
                    button { class: "btn flat icon", title: "Next", "aria-label": "Next", Icon { name: "skip-end-fill" } }
                }
                div { class: "seek-row",
                    div { class: "seek", role: "slider", "aria-label": "Seek", "aria-valuemin": "0", "aria-valuemax": "100", "aria-valuenow": "0",
                        span { class: "seek-trough" }
                        span { class: "seek-fill", style: "width: 0%" }
                        span { class: "seek-knob", style: "left: 0%" }
                    }
                }
            }
        }
    }
}

#[component]
fn Tabs(searching: bool) -> Element {
    let mut app: App = use_context();
    rsx! {
        nav { class: "view-switcher-bar", "aria-label": "Library",
            button { "aria-current": if !searching { "page" }, onclick: move |_| app.view.set(View::Downloads), Icon { name: "music-note-beamed" } span { "Music" } }
            button { Icon { name: "book" } span { "Books" } }
            button { Icon { name: "folder2-open" } span { "Files" } }
            button { "aria-current": if searching { "page" }, onclick: move |_| app.view.set(View::Search), Icon { name: "search" } span { "Search" } }
        }
    }
}
