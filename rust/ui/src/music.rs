//! Home, Downloads, Playlists, Artists, and the pages of an album, artist and playlist

use crate::data::{AlbumPage, AlbumRef, Artist, ArtistPage, ArtistRef, Song, SongRef};
use crate::parts::*;
use crate::state::{once, App, Dialog, Page, Place, Sort, WINDOW};
use crate::{computer, web};
use dioxus::prelude::*;
use std::rc::Rc;

/// What a song can do in a list of your own songs
fn song_actions(app: App, song: &SongRef, list: Option<(String, usize, usize)>) -> Vec<MenuAction> {
    let with = |run: fn(App, &SongRef)| {
        let song = song.clone();
        move || run(app, &song)
    };
    let mut actions = Vec::new();
    let own_list = list.filter(|(id, ..)| id != "favourites");
    if let Some((id, at, length)) = own_list.clone() {
        let (up, down) = (id.clone(), id);
        if at > 0 {
            actions.push(action("Move up", "arrow-up", move || app.move_in_playlist(&up, at, at - 1)));
        }
        if at + 1 < length {
            actions.push(action("Move down", "arrow-down", move || app.move_in_playlist(&down, at, at + 1)));
        }
    }
    actions.extend([
        action(if app.is_favourite(song) { "Remove favourite" } else { "Favourite" }, "heart", with(|app, song| app.toggle_favourite(song))),
        action("Play next", "skip-end", with(|app, song| app.play_next(song))),
        action("Enqueue", "plus-square", with(|app, song| app.enqueue(song))),
        action("Add to playlist…", "music-note-list", with(|mut app, song| app.dialog.set(Some(Dialog::AddToPlaylist(song.clone()))))),
        action("Track information", "info-circle", with(|app, song| app.go(Place::Track(song.clone())))),
    ]);
    if web::COMPUTER && !song.online && !song.book {
        actions.extend([
            action("Edit tags…", "pencil", with(|mut app, song| app.dialog.set(Some(Dialog::Tags(song.clone()))))),
            action("Repair audio…", "bandaid", with(|mut app, song| app.dialog.set(Some(Dialog::Repair(song.clone()))))),
        ]);
    }
    actions.extend([
        action(if song.online { "Download to library" } else { "Save original…" }, "download", with(|app, song| app.download(song))),
        action("Save as Opus 128", "arrow-clockwise", with(|app, song| app.save_audio(song, "Opus 128"))),
        action("Save as MP3 320", "arrow-clockwise", with(|app, song| app.save_audio(song, "MP3 320"))),
    ]);
    if let Some((id, ..)) = own_list {
        let song = song.clone();
        actions.push(action("Remove from playlist", "x", move || app.remove_from_playlist(&id, &song)));
    }
    actions
}

/// The rows open their menu only when asked, so a long list stays light
fn actions_if_open(app: App, song: &SongRef, list: Option<(String, usize, usize)>) -> Vec<MenuAction> {
    match &*app.popover.read() {
        Some(crate::state::Popover::Row(id)) if *id == song.id => song_actions(app, song, list),
        _ => Vec::new(),
    }
}

// Home

#[component]
pub fn Home() -> Element {
    let app: App = use_context();
    let library = (app.library)();
    let plays = app.plays.read();
    let mut again: Vec<SongRef> = library.songs.iter().filter(|s| plays.get(&s.id).is_some_and(|n| *n > 0)).cloned().collect();
    again.sort_by_key(|s| std::cmp::Reverse(plays[&s.id]));
    let favourites = app.favourites.read().clone();
    let queue = app.queue.read().songs.clone();
    let feed = (app.feed)();
    let quick = once(queue.into_iter().chain(favourites.iter().cloned()).filter(|s| !s.book).chain(again.iter().cloned()).chain(feed.iter().cloned()).take(200));
    let quick: Vec<SongRef> = quick.into_iter().take(6).collect();
    let greeting = match web::hour() {
        0..12 => "Good morning",
        12..18 => "Good afternoon",
        _ => "Good evening",
    };
    let mood = (app.mood)();
    let feed_for = (app.feed_for)();
    let error = (app.feed_error)();
    let all_quick = quick.clone();
    rsx! {
        div { class: "music-home",
            div { class: "home-title",
                div { h1 { "{greeting}" } }
                button { disabled: (app.feed_loading)(), title: "Refresh recommendations", onclick: move |_| app.load_home(mood), Icon { name: "arrow-clockwise" } " Refresh" }
            }
            Scroller { class: "home-chips", small: true, label: "Music moods",
                for name in ["All", "Chill", "Focus", "Workout", "Jazz", "Indie", "Electronic"] {
                    button { key: "{name}", "aria-pressed": "{name == mood}", onclick: move |_| app.load_home(name), "{name}" }
                }
            }
            if !quick.is_empty() {
                section { class: "home-section",
                    div { class: "home-section-heading",
                        div { h2 { "Quick Picks" } }
                        button { onclick: move |_| app.play(all_quick.clone(), 0), Icon { name: "play-fill" } " Play All" }
                    }
                    div { class: "home-quick-grid",
                        for (index , song) in quick.iter().cloned().enumerate() {
                            QuickPick { key: "{song.id}", song, songs: quick.clone(), index }
                        }
                    }
                }
            }
            Shelf { title: if mood == "All" { "Made for Your Next Listen".to_string() } else { format!("{mood} Picks") }, caption: if feed_for.is_empty() { String::new() } else { format!("Because you listened to {feed_for}") }, songs: feed }
            if (app.feed_loading)() {
                div { role: "status", class: "home-loading", span {} " Finding your next listen…" }
            }
            if !error.is_empty() {
                div { class: "home-empty",
                    p { "{error}" }
                    button { onclick: move |_| app.load_home(mood), "Try Again" }
                }
            }
            Shelf { title: "Listen Again", songs: again }
            if !library.albums.is_empty() {
                section { class: "home-section",
                    div { class: "home-section-heading",
                        div { h2 { "Albums" } }
                        button { onclick: move |_| app.open_albums(), "See All" }
                    }
                    Scroller { class: "home-shelf",
                        for album in library.albums.iter().take(12).cloned() {
                            article { class: "home-card", key: "{album.id}",
                                button { class: "home-cover", onclick: { let id = album.id.clone(); move |_| if app.is_tap() { app.go(Place::Album(id.clone())) } }, Artwork { src: "{album.artwork}" } }
                                button { class: "home-track-title", onclick: { let id = album.id.clone(); move |_| if app.is_tap() { app.go(Place::Album(id.clone())) } }, "{album.title}" }
                                p { "{album.artist}" }
                            }
                        }
                    }
                }
            }
            if !library.artists.is_empty() {
                section { class: "home-section",
                    div { class: "home-section-heading",
                        div { h2 { "Artists" } }
                        button { onclick: move |_| app.go(Place::Artists), "See All" }
                    }
                    Scroller { class: "home-shelf",
                        for artist in library.artists.iter().take(10).cloned() {
                            ArtistCard { key: "{artist.name}", note: "Artist", artist }
                        }
                    }
                }
            }
            if library.songs.is_empty() && favourites.is_empty() {
                div { class: "home-collection-note",
                    Icon { name: "collection" }
                    div {
                        h3 { "Start Your Library" }
                        p { "Import music or favourite songs." }
                    }
                    button { onclick: move |_| app.import(false, false), "Import Music…" }
                }
            }
        }
    }
}

#[component]
fn QuickPick(song: SongRef, songs: Vec<SongRef>, index: usize) -> Element {
    let app: App = use_context();
    let (right, held) = (song.clone(), song.clone());
    rsx! {
        div { class: "home-quick-item", oncontextmenu: move |e| song_menu(app, &e, &right),
            button { class: "home-quick", onpointerdown: move |e| app.press(&e, &held),
                onclick: move |_| {
                    if app.is_tap() {
                        app.play(songs.clone(), index);
                    }
                },
                Artwork { src: "{song.artwork}" }
                span {
                    strong { "{song.title}" }
                    small { "{song.artist}" }
                }
                Icon { name: "play-fill" }
            }
            QueueActions { song, compact: true, class: "quick-queue-add" }
        }
    }
}

#[component]
fn Shelf(title: String, #[props(default)] caption: String, songs: Vec<SongRef>) -> Element {
    let app: App = use_context();
    if songs.is_empty() {
        return rsx! {};
    }
    let all = songs.clone();
    rsx! {
        section { class: "home-section",
            div { class: "home-section-heading",
                div {
                    if !caption.is_empty() { p { "{caption}" } }
                    h2 { "{title}" }
                }
                button { onclick: move |_| app.play(all.clone(), 0), Icon { name: "play-fill" } " Play All" }
            }
            Scroller { class: "home-shelf",
                for (index , song) in songs.iter().take(12).cloned().enumerate() {
                    SongCard { key: "{song.id}", song, songs: songs.clone(), index }
                }
            }
        }
    }
}

#[component]
fn SongCard(song: SongRef, songs: Vec<SongRef>, index: usize) -> Element {
    let app: App = use_context();
    let favourite = app.is_favourite(&song);
    let play = use_callback(move |()| {
        if app.is_tap() {
            app.play(songs.clone(), index);
        }
    });
    let (right, cover, title, liked) = (song.clone(), song.clone(), song.clone(), song.clone());
    rsx! {
        article { class: "home-card", oncontextmenu: move |e| song_menu(app, &e, &right),
            button { class: "home-cover", "aria-label": "Play {song.title}", onpointerdown: move |e| app.press(&e, &cover), onclick: move |_| play.call(()),
                Artwork { src: "{song.artwork}" }
                span { class: "cover-play", Icon { name: "play-fill" } }
            }
            button { class: "home-track-title", onpointerdown: move |e| app.press(&e, &title), onclick: move |_| play.call(()), "{song.title}" }
            p { "{song.artist}" }
            div { class: "home-card-actions",
                QueueActions { song: song.clone() }
                button { title: "Favourite {song.title}", "aria-pressed": "{favourite}", onclick: move |_| app.toggle_favourite(&liked), Icon { name: if favourite { "heart-fill" } else { "heart" } } }
            }
        }
    }
}

#[component]
fn ArtistCard(artist: Rc<Artist>, note: String) -> Element {
    let app: App = use_context();
    let name = artist.name.clone();
    rsx! {
        button { class: "home-artist",
            onclick: move |_| {
                if app.is_tap() {
                    app.go(Place::Artist(name.clone()));
                }
            },
            Artwork { src: "{artist.artwork}", round: true }
            strong { "{artist.name}" }
            span { "{note}" }
        }
    }
}

// The other tabs

#[component]
pub fn Artists() -> Element {
    let app: App = use_context();
    let library = (app.library)();
    let about = |a: &Artist| dots(&[&count(a.songs.len(), "track"), &if a.albums.is_empty() { String::new() } else { count(a.albums.len(), "album") }]);
    rsx! {
        section { class: "music-home artists-home",
            div { class: "home-title", div { h1 { "Artists" } } }
            if library.artists.is_empty() {
                div { class: "home-empty",
                    Icon { name: "mic" }
                    h2 { "No Artists Yet" }
                    p { "Save or favourite a song to start." }
                    button { onclick: move |_| app.go_search(), "Search Music" }
                }
            } else {
                div { class: "home-artist-grid",
                    for artist in library.artists.iter().cloned() {
                        ArtistCard { key: "{artist.name}", note: about(&artist), artist }
                    }
                }
            }
        }
    }
}

#[component]
pub fn Downloads() -> Element {
    let app: App = use_context();
    let library = (app.library)();
    let here: Vec<SongRef> = library.songs.iter().filter(|song| !song.online).cloned().collect();
    let total = here.len();
    if total == 0 {
        return rsx! {
            div { class: "status-page",
                Icon { name: "download" }
                h1 { class: "title-1", "No Downloads" }
                p { "Songs you download or import appear here." }
                div { class: "button-row",
                    button { class: "btn pill suggested", onclick: move |_| app.import(false, false), "Import Music…" }
                    button { class: "btn pill", onclick: move |_| app.go_search(), "Search Online" }
                }
            }
        };
    }
    rsx! { SongList { songs: here, about: count(total, "song") + " saved on this device" } }
}

/// `sorts`: with a choice of how to sort them
#[component]
fn SongList(songs: Vec<SongRef>, about: String, #[props(default)] sorts: bool) -> Element {
    let mut app: App = use_context();
    let left = songs.len().saturating_sub((app.window)());
    rsx! {
        section { "data-screen-label": "Music", class: "page wide-page",
            div { class: "page-toolbar",
                span { class: "dim-label", "{about}" }
                if sorts { Sorts {} }
            }
            div { class: "boxed-list track-list",
                for (index , song) in songs.iter().take((app.window)()).cloned().enumerate() {
                    TrackRow { key: "{song.id}", song: song.clone(), actions: actions_if_open(app, &song, None),
                        span { class: "track-num", "{index + 1}" }
                        span { class: "row-text",
                            span { class: "row-title", "{song.title}" }
                            span { class: "row-subtitle", "{song.artist}" }
                        }
                        span { class: "track-album", "{song.album_name()}" }
                        span { class: "track-fmt", "{song.format_name()}" }
                        span { class: "track-dur", {time(song.seconds)} }
                    }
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
fn Sorts() -> Element {
    let mut app: App = use_context();
    rsx! {
        Choices { label: "Sort by", small: true, options: vec![("Recent", Sort::Recent), ("Title", Sort::Title), ("Artist", Sort::Artist)], chosen: (app.sort)(), on_choose: move |sort| app.sort.set(sort) }
    }
}

#[component]
fn NoMusic() -> Element {
    let app: App = use_context();
    rsx! {
        div { class: "status-page",
            Icon { name: "music-note-beamed" }
            h1 { class: "title-1", "No Music Yet" }
            p { "Import files or search online." }
            div { class: "button-row",
                button { class: "btn pill suggested", onclick: move |_| app.import(false, false), "Import Music…" }
                button { class: "btn pill", onclick: move |_| app.go_search(), "Search Online" }
            }
        }
    }
}

/// All songs, on a computer
#[component]
pub fn Tracks() -> Element {
    let app: App = use_context();
    let mut songs = (app.library)().songs.clone();
    match (app.sort)() {
        Sort::Recent => songs.sort_by_key(|s| s.days_since_added),
        Sort::Title => songs.sort_by_cached_key(|s| s.title.to_lowercase()),
        Sort::Artist => songs.sort_by_cached_key(|s| s.artist.to_lowercase()),
    }
    if songs.is_empty() {
        return rsx! { NoMusic {} };
    }
    let about = count(songs.len(), "track");
    rsx! { SongList { songs, about, sorts: true } }
}

/// All albums, on a computer
#[component]
pub fn Albums() -> Element {
    let app: App = use_context();
    let library = (app.library)();
    if library.albums.is_empty() {
        return rsx! { NoMusic {} };
    }
    rsx! {
        section { "data-screen-label": "Music", class: "page wide-page",
            div { class: "page-toolbar",
                span { class: "dim-label", {dots(&[&count(library.albums.len(), "album"), &count(library.songs.len(), "track")])} }
                Sorts {}
            }
            AlbumGrid {}
        }
    }
}

#[component]
pub fn Playlists() -> Element {
    let mut app: App = use_context();
    let library = (app.library)();
    rsx! {
        section { class: "playlist-library page", "aria-label": "Playlists",
            div { class: "page-heading",
                h1 { class: "title-2", "Playlists" }
                button { class: "btn", onclick: move |_| app.dialog.set(Some(Dialog::NewPlaylist(None))), Icon { name: "plus-lg" } "New Playlist…" }
            }
            div { class: "boxed-list playlist-library-list",
                for list in app.all_playlists() {
                    button { class: "row activatable", key: "{list.id}", onclick: { let id = list.id.clone(); move |_| app.go(Place::Playlist(id.clone())) },
                        i { class: if list.id == "favourites" { "bi bi-heart-fill row-icon" } else { "bi bi-music-note-list row-icon" } }
                        span { class: "row-text",
                            span { class: "row-title", "{list.name}" }
                            span { class: "row-subtitle", {count(list.songs.len(), "song")} }
                        }
                        i { class: "bi bi-chevron-right dim-label" }
                    }
                }
            }
        }
        if !web::COMPUTER && !library.albums.is_empty() {
            section { "data-screen-label": "Music", class: "page wide-page",
                div { class: "page-toolbar",
                    h2 { class: "title-2", id: "library-albums", "Albums" }
                    Sorts {}
                }
                AlbumGrid {}
            }
        }
    }
}

#[component]
fn AlbumGrid() -> Element {
    let app: App = use_context();
    let library = (app.library)();
    let mut albums = library.albums.clone();
    let sort = (app.sort)();
    match sort {
        Sort::Recent => albums.sort_by_key(|a| a.days_since_added),
        Sort::Title => albums.sort_by_key(|a| a.title.to_lowercase()),
        Sort::Artist => albums.sort_by_key(|a| a.artist.to_lowercase()),
    }
    let playing = app.queue.read().current().filter(|s| !s.book).map(|s| (s.artist.clone(), s.album.clone()));
    rsx! {
        div { class: "album-grid",
            for album in albums {
                div { class: "album-card", key: "{album.id}", "data-current": "{playing.as_ref().is_some_and(|(artist, title)| *artist == album.artist && *title == album.title)}",
                    onclick: { let id = album.id.clone(); move |_| app.go(Place::Album(id.clone())) },
                    div { class: "cover",
                        Cover { src: "{album.artwork}" }
                        button { class: "btn circular suggested cover-action", title: "Play", "aria-label": "Play album",
                            onclick: {
                                let songs = album.songs.clone();
                                move |e: MouseEvent| {
                                    e.stop_propagation();
                                    app.play(songs.clone(), 0);
                                }
                            },
                            Icon { name: "play-fill" }
                        }
                    }
                    div { class: "card-title", "{album.title}" }
                    div { class: "card-subtitle", {dots(&[&album.artist, &album.year])} }
                }
            }
        }
    }
}

// Pages

#[component]
pub fn PlaylistPage(id: String) -> Element {
    let mut app: App = use_context();
    let Some(list) = app.playlist(&id) else { return rsx! {} };
    let own = list.id != "favourites";
    let length = list.songs.len();
    let meta = count(length, "song") + if own { "" } else { " · updated automatically" };
    let songs = list.songs.clone();
    let asked = list.clone();
    rsx! {
        section { "data-screen-label": "Playlist", class: "page",
            div { class: "page-heading",
                div {
                    h1 { class: "title-2", "{list.name}" }
                    div { class: "dim-label", "{meta}" }
                }
                div { class: "button-row",
                    if length > 0 {
                        button { class: "btn suggested", onclick: move |_| app.play(songs.clone(), 0), Icon { name: "play-fill" } "Play" }
                    }
                    if own {
                        button { class: "btn destructive", onclick: move |_| app.dialog.set(Some(Dialog::DeletePlaylist(asked.clone()))), "Delete Playlist…" }
                    }
                }
            }
            if length > 0 {
                if web::COMPUTER && own {
                    computer::Draggable { list: list.id.clone(), length,
                        for (index , song) in list.songs.iter().cloned().enumerate() {
                            PlaylistRow { key: "{song.id}", song, list: list.id.clone(), index, length, grip: true }
                        }
                    }
                } else {
                    div { class: "boxed-list track-list playlist-rows",
                        for (index , song) in list.songs.iter().cloned().enumerate() {
                            PlaylistRow { key: "{song.id}", song, list: list.id.clone(), index, length, grip: false }
                        }
                    }
                }
            } else {
                div { class: "status-page compact",
                    Icon { name: "music-note-list" }
                    h2 { class: "title-2", if own { "Playlist Is Empty" } else { "No Favourites Yet" } }
                    p { if own { "Add songs from a song’s menu." } else { "Tap the heart on a song to add it." } }
                }
            }
        }
    }
}

/// `grip`: it can be dragged, inside `Draggable`
#[component]
fn PlaylistRow(song: SongRef, list: String, index: usize, length: usize, grip: bool) -> Element {
    let app: App = use_context();
    let (dragging, drop) = try_use_context::<computer::Drag>().filter(|_| grip).map_or((false, None), |drag| drag.look(index, length));
    rsx! {
        TrackRow { song: song.clone(), actions: actions_if_open(app, &song, Some((list, index, length))), dragging, drop,
            if grip { i { class: "bi bi-grip-vertical drag-handle", "aria-hidden": "true" } }
            span { class: "track-num", "{index + 1}" }
            span { class: "row-text",
                span { class: "row-title", "{song.title}" }
                span { class: "row-subtitle", "{song.artist}" }
            }
            span { class: "track-dur", {time(song.seconds)} }
        }
    }
}

/// An album in your library
#[component]
pub fn OwnAlbum(id: String) -> Element {
    let app: App = use_context();
    let Some(album) = app.library.read().album(&id) else { return rsx! {} };
    let (all, mixed, artist) = (album.songs.clone(), album.songs.clone(), album.artist.clone());
    rsx! {
        section { "data-screen-label": "Album", class: "page",
            div { class: "hero",
                div { class: "hero-cover", Cover { src: "{album.artwork}" } }
                div { class: "hero-text",
                    h1 { class: "title-1", "{album.title}" }
                    button { class: "link-button", onclick: move |_| app.go(Place::Artist(artist.clone())), "{album.artist}" }
                    div { class: "dim-label", {dots(&[&album.year, &count(album.songs.len(), "track"), &album.format])} }
                    div { class: "button-row",
                        button { class: "btn pill suggested", onclick: move |_| app.play(all.clone(), 0), Icon { name: "play-fill" } "Play" }
                        button { class: "btn pill", onclick: move |_| app.shuffle(mixed.clone()), Icon { name: "shuffle" } "Shuffle" }
                    }
                }
            }
            div { class: "boxed-list track-list",
                for (index , song) in album.songs.iter().cloned().enumerate() {
                    TrackRow { key: "{song.id}", song: song.clone(), actions: actions_if_open(app, &song, None),
                        span { class: "track-num", "{index + 1}" }
                        span { class: "row-text", span { class: "row-title", "{song.title}" } }
                        span { class: "track-fmt", "{song.format_name()}" }
                        span { class: "track-dur", {time(song.seconds)} }
                    }
                }
            }
        }
    }
}

/// The top of an artist's or online album's page
#[component]
fn Hero(name: String, artwork: String, #[props(default)] round: bool, meta: String, songs: Vec<SongRef>, children: Element) -> Element {
    let app: App = use_context();
    let mixed = songs.clone();
    let icon = if round { "person" } else { "music-note-beamed" };
    rsx! {
        div { class: "hero",
            div { class: if round { "hero-cover round" } else { "hero-cover" }, Cover { src: artwork, icon } }
            div { class: "hero-text",
                h1 { class: "title-1", "{name}" }
                {children}
                if !meta.is_empty() { div { class: "dim-label", "{meta}" } }
                if !songs.is_empty() {
                    div { class: "button-row",
                        button { class: "btn pill suggested", onclick: move |_| app.play(songs.clone(), 0), Icon { name: "play-fill" } "Play" }
                        button { class: "btn pill", onclick: move |_| app.shuffle(mixed.clone()), Icon { name: "shuffle" } "Shuffle" }
                    }
                }
            }
        }
    }
}

#[component]
fn PageStatus(loading: bool, error: Option<String>, on_retry: EventHandler<()>) -> Element {
    rsx! {
        div { class: "android-search-status", role: "status", "aria-live": "polite",
            if loading { "Loading…" }
            if let Some(error) = error {
                span { "{error}" }
                button { onclick: move |_| on_retry.call(()), "Retry" }
            }
        }
    }
}

fn parts<T: Clone>(page: Option<&Page<T>>) -> (Option<T>, bool, Option<String>) {
    match page {
        Some(Page::Ready(data)) => (Some(data.clone()), false, None),
        Some(Page::Loading) => (None, true, None),
        Some(Page::Failed(error)) => (None, false, Some(error.clone())),
        None => (None, false, None),
    }
}

/// One page for every artist: what you have first, then what YouTube Music has
#[component]
pub fn ArtistView(id: String) -> Element {
    let app: App = use_context();
    let library = (app.library)();
    let own = library.artist(&id);
    let known = app.artists.read().get(&id).cloned().unwrap_or_default();
    let (page, loading, error) = parts::<ArtistPage>(app.artist_pages.read().get(&id));
    let page = page.unwrap_or_default();
    let mut mine = own.as_ref().map(|a| a.songs.clone()).unwrap_or_default();
    let plays = app.plays.read();
    mine.sort_by_key(|s| std::cmp::Reverse(plays.get(&s.id).copied().unwrap_or(0)));
    let first = |options: [&str; 4]| options.into_iter().find(|o| !o.is_empty()).unwrap_or_default().to_string();
    let own_name = own.as_ref().map_or("", |a| &a.name);
    let own_artwork = own.as_ref().map_or("", |a| &a.artwork);
    let in_library = if mine.is_empty() { String::new() } else { count(mine.len(), "song") + " in your library" };
    let own_albums = own.as_ref().map(|a| a.albums.clone()).unwrap_or_default();
    let is_new = |a: &&AlbumRef| !own_albums.iter().any(|o| o.title.to_lowercase() == a.title.to_lowercase());
    let new_albums: Vec<AlbumRef> = page.albums.iter().filter(is_new).cloned().collect();
    let singles: Vec<AlbumRef> = page.singles.iter().filter(is_new).cloned().collect();
    let retry = id.clone();
    rsx! {
        section { "data-screen-label": "Artist", class: "page artist-page", key: "{id}",
            Hero { round: true, name: first([&page.name, own_name, &known.name, "Artist"]), artwork: first([&page.artwork, own_artwork, &known.artwork, ""]),
                meta: dots(&[&page.listeners, &in_library]), songs: if page.songs.is_empty() { mine.clone() } else { page.songs.clone() },
            }
            Songs { title: "In Your Library", songs: mine }
            Songs { title: "Popular", songs: page.songs, more_of: Some(page.more_songs).filter(|list| !list.is_empty()) }
            if !own_albums.is_empty() || !new_albums.is_empty() {
                section {
                    Heading { title: "Albums" }
                    Scroller { class: "home-shelf",
                        for album in own_albums.iter().cloned() {
                            button { class: "search-card", key: "{album.id}", onclick: { let id = album.id.clone(); move |_| app.go(Place::Album(id.clone())) },
                                Artwork { src: "{album.artwork}" }
                                strong { "{album.title}" }
                                small { if album.year.is_empty() { "{album.artist}" } else { "{album.year}" } }
                            }
                        }
                        for album in new_albums { AlbumCard { key: "{album.id}", album } }
                    }
                }
            }
            if !singles.is_empty() {
                section {
                    Heading { title: "Singles & EPs" }
                    Scroller { class: "home-shelf",
                        for album in singles { AlbumCard { key: "{album.id}", album } }
                    }
                }
            }
            if !page.similar.is_empty() {
                section {
                    Heading { title: "Similar Artists" }
                    Scroller { class: "home-shelf",
                        for artist in page.similar.iter().cloned() {
                            button { class: "home-artist", key: "{artist.id}", onclick: { let artist = artist.clone(); move |_| app.open_artist(artist.clone()) },
                                Artwork { src: "{artist.artwork}", round: true }
                                strong { "{artist.name}" }
                            }
                        }
                    }
                }
            }
            if !page.description.is_empty() { About { text: page.description } }
            PageStatus { loading, error, on_retry: move |()| app.load_artist(&retry) }
        }
    }
}

#[component]
fn AlbumCard(album: AlbumRef) -> Element {
    let app: App = use_context();
    let opened = album.clone();
    rsx! {
        button { class: "search-card", onclick: move |_| app.open_album(opened.clone()),
            Artwork { src: "{album.artwork}" }
            strong { "{album.title}" }
            small { if album.year.is_empty() { "{album.artist}" } else { "{album.year}" } }
        }
    }
}

/// The first five, and the rest behind See All
#[component]
fn Songs(title: &'static str, songs: Vec<SongRef>, #[props(default)] more_of: Option<String>) -> Element {
    let app: App = use_context();
    let mut all = use_signal(|| false);
    let mut full = use_signal(|| None::<Vec<SongRef>>);
    let mut busy = use_signal(|| false);
    if songs.is_empty() {
        return rsx! {};
    }
    let library = (app.library)();
    let more = !all() && (more_of.is_some() || songs.len() > 5);
    let list = if all() { full().unwrap_or(songs) } else { songs.into_iter().take(5).collect() };
    let open = move |()| {
        let more_of = more_of.clone();
        async move {
            if let Some(list) = more_of {
                busy.set(true);
                let songs = crate::data::artist_songs(list).await;
                busy.set(false);
                match songs {
                    Ok(songs) => full.set(Some(songs)),
                    Err(error) => return app.say(error),
                }
            }
            all.set(true);
        }
    };
    rsx! {
        section {
            Heading { title, action: more.then(|| if busy() { "Loading…" } else { "See All" }.to_string()), busy: busy(), on_action: open }
            div { class: "search-songs",
                for (index , song) in list.iter().cloned().enumerate() {
                    SongRow { key: "{song.id}", owned: library.owns(&song), song, on_play: { let list = list.clone(); move |()| app.play(list.clone(), index) } }
                }
            }
        }
    }
}

#[component]
fn About(text: String) -> Element {
    let mut open = use_signal(|| false);
    let long = text.encode_utf16().count() > 280;
    rsx! {
        section {
            div { class: "search-heading",
                h2 { "About" }
                if long {
                    button { "aria-expanded": "{open}", onclick: move |_| open.toggle(), if open() { "Less" } else { "More" } }
                }
            }
            p { class: "artist-about", "data-open": if open() { "true" }, "{text}" }
        }
    }
}

/// An album on YouTube Music
#[component]
pub fn OnlineAlbum(id: String) -> Element {
    let app: App = use_context();
    let library = (app.library)();
    let (page, loading, error) = parts::<AlbumPage>(app.album_pages.read().get(&id));
    let AlbumPage { album, songs } = page.unwrap_or_else(|| AlbumPage { album: app.albums.read().get(&id).cloned().unwrap_or_default(), songs: Vec::new() });
    let seconds: u32 = songs.iter().map(|s| s.seconds).sum();
    let known = |n: u32, text: String| if n > 0 { text } else { String::new() };
    let meta = dots(&[&album.year, &known(songs.len() as u32, count(songs.len(), "song")), &known(seconds, format!("{} min", (seconds + 30) / 60))]);
    let artist = ArtistRef { id: album.artist_id.clone(), name: album.artist.clone(), ..ArtistRef::default() };
    let retry = id.clone();
    rsx! {
        section { "data-screen-label": "Album", class: "page artist-page", key: "{id}",
            Hero { name: if album.title.is_empty() { "Album" } else { album.title.as_str() }, artwork: album.artwork, meta, songs: songs.clone(),
                if !album.artist.is_empty() {
                    button { class: "link-button", onclick: move |_| app.open_artist(artist.clone()), "{album.artist}" }
                }
            }
            div { class: "search-songs",
                for (index , song) in songs.iter().cloned().enumerate() {
                    SongRow { key: "{song.id}", number: index + 1, owned: library.owns(&song), song, on_play: { let songs = songs.clone(); move |()| app.play(songs.clone(), index) } }
                }
            }
            PageStatus { loading, error, on_retry: move |()| app.load_album(&retry) }
        }
    }
}

/// What is known about a song's file
#[component]
pub fn TrackPage(song: SongRef) -> Element {
    let app: App = use_context();
    let plays = app.plays.read().get(&song.id).copied().unwrap_or(0);
    let or = |text: &str, other: &str| if text.is_empty() { other.to_string() } else { text.to_string() };
    let format = or(&song.format, "Stream");
    let cards = [
        ("Plays", plays.to_string(), "since it was added".to_string()),
        ("Length", time(song.seconds), format.clone()),
        ("Format", format.clone(), if song.sample_rate > 0 { format!("{} Hz", song.sample_rate) } else { String::new() }),
        ("Size", size_or(&song, "—"), String::new()),
    ];
    let fields = [
        ("Path", if song.online { "Online stream".into() } else { crate::data::file_of(&song) }),
        ("Album", or(&song.album, "—")),
        ("Artist", song.artist.clone()),
        ("Format", format),
        ("Bitrate", bitrate(&song)),
        ("Channels", if song.channels > 0 { song.channels.to_string() } else { "Not reported".into() }),
    ];
    rsx! {
        section { "data-screen-label": "Track", class: "page",
            h1 { class: "title-1", "{song.title}" }
            div { class: "hero-subtitle", "{song.artist} · {song.album}" }
            div { class: "stat-grid",
                for (name , value , note) in cards {
                    div { class: "stat-card", key: "{name}",
                        div { class: "caption-heading", "{name}" }
                        div { class: "stat-value numeric", "{value}" }
                        div { class: "dim-label", "{note}" }
                    }
                }
            }
            h2 { class: "group-title", "File" }
            div { class: "boxed-list",
                for (name , value) in fields { Property { key: "{name}", name, value } }
            }
        }
    }
}

pub fn size_or(song: &Song, other: &str) -> String {
    if song.bytes > 0 { megabytes(song.bytes) } else { other.into() }
}

pub fn bitrate(song: &Song) -> String {
    if song.bitrate > 0 { format!("{} kbps", (song.bitrate + 500) / 1000) } else { "Not reported".into() }
}

#[component]
pub fn Property(name: &'static str, value: String) -> Element {
    rsx! {
        div { class: "row property-row",
            span { class: "row-text",
                span { class: "row-subtitle", "{name}" }
                span { class: "row-title mono", "{value}" }
            }
        }
    }
}
