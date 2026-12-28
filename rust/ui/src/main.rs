//! Timbre's screens. See ../README.md.

mod books;
mod care;
mod computer;
mod data;
mod dialogs;
mod find;
mod music;
mod now;
mod parts;
mod search;
mod settings;
mod state;
mod web;

use dioxus::prelude::*;
use parts::Icon;
use state::{App, Place};
use wasm_bindgen::{closure::Closure, JsCast, JsValue};

fn main() {
    launch(Timbre);
}

#[component]
fn Timbre() -> Element {
    let app = use_context_provider(App::start);
    use_hook(move || {
        listen(app);
        app.look();
        app.load_home("All");
        if web::COMPUTER && web::has_core() {
            app.start_care();
        }
        spawn(async move {
            loop {
                if web::has_core() {
                    web::sleep(250).await;
                    app.look();
                } else {
                    web::sleep(1000).await;
                    app.tick();
                }
            }
        });
    });
    app.remember_changes();
    app.keep_faces();
    let theme = if (app.paper)() { "Paper" } else { "Dark" };
    use_effect(move || {
        if let Some(body) = web::element("body") {
            let _ = body.set_attribute("data-theme", if (app.paper)() { "Paper" } else { "Dark" });
        }
    });
    let place = (app.place)();
    let narrow = app.narrow();
    let top_bar = web::COMPUTER && !narrow && (app.top_bar)();
    let tabs = if web::COMPUTER { matches!(place, Place::Home | Place::Downloads | Place::Playlists | Place::Albums | Place::Tracks) } else { place.is_music() };
    rsx! {
        div { id: "shell", "data-theme": theme, "data-narrow": if narrow { "1" } else { "0" }, "data-nav": if top_bar { "top" } else { "side" }, "data-phone-header": if web::COMPUTER { "0" } else { "1" },
            onclick: move |_| {
                if app.is_tap() {
                    app.close_menus();
                }
            },
            onpointermove: move |e| app.press_moved(&e),
            onpointerup: move |_| app.press_ended(),
            onpointercancel: move |_| app.press_ended(),
            div { class: "shell-body",
                if !narrow && !top_bar { Sidebar {} }
                div { class: "content-column",
                    Header {}
                    div { class: "music-content",
                        if tabs { MusicTabs {} }
                        main { class: "view",
                            Jobs {}
                            match place {
                                Place::Home => rsx! { music::Home {} },
                                Place::Downloads => rsx! { music::Downloads {} },
                                Place::Playlists => rsx! { music::Playlists {} },
                                Place::Artists => rsx! { music::Artists {} },
                                Place::Albums => rsx! { music::Albums {} },
                                Place::Tracks => rsx! { music::Tracks {} },
                                Place::Artist(id) => rsx! { music::ArtistView { key: "{id}", id: "{id}" } },
                                Place::Album(id) if id.starts_with("web:") => rsx! { music::OnlineAlbum { key: "{id}", id: "{id}" } },
                                Place::Album(id) => rsx! { music::OwnAlbum { id } },
                                Place::Playlist(id) => rsx! { music::PlaylistPage { id } },
                                Place::Books => rsx! { books::Books {} },
                                Place::Book(id) => rsx! { books::BookPage { id } },
                                Place::Files => rsx! { books::Files {} },
                                Place::Search => rsx! { search::Search {} },
                                Place::Track(song) => rsx! { music::TrackPage { song } },
                                Place::Settings => rsx! { settings::Settings {} },
                            }
                        }
                    }
                }
            }
            now::PlayerBar {}
            if narrow { Tabs {} }
            if (app.now_open)() { now::NowPlaying {} }
            dialogs::Sheets {}
        }
        dialogs::Questions {}
        if let Some(menu) = (app.song_menu)() {
            dialogs::SongMenuPopup { key: "{menu.song.id}{menu.y}", menu }
        }
        if !app.css.read().is_empty() {
            style { {app.css} }
        }
    }
}

/// What reaches the screens from outside: the size of the window, and the phone's Back button through
/// `timbreBack()`, which answers whether there was something to go back from
fn listen(mut app: App) {
    web::listen_for_answers();
    if web::COMPUTER {
        computer::listen_for_keys(app);
    }
    let runtime = dioxus::core::Runtime::current();
    let inside = move |work: &mut dyn FnMut()| {
        let _guard = dioxus::core::RuntimeGuard::new(runtime.clone());
        dioxus::core::Runtime::current().in_scope(ScopeId::ROOT, work);
    };
    let again = inside.clone();
    let shared_inside = inside.clone();
    let resize = Closure::<dyn FnMut()>::new(move || {
        again(&mut || {
            let width = web::width();
            if *app.width.peek() != width {
                app.width.set(width);
            }
        })
    });
    let back = Closure::<dyn FnMut() -> bool>::new(move || {
        let mut handled = false;
        inside(&mut || handled = app.system_back());
        handled
    });
    let _ = web::window().add_event_listener_with_callback("resize", resize.as_ref().unchecked_ref());
    let _ = js_sys::Reflect::set(&web::window(), &JsValue::from_str("timbreBack"), back.as_ref());
    let shared = Closure::<dyn FnMut(String)>::new(move |text: String| shared_inside(&mut || app.open_shared(text.clone())));
    let _ = js_sys::Reflect::set(&web::window(), &JsValue::from_str("timbreOpen"), shared.as_ref());
    shared.forget();
    resize.forget();
    back.forget();
}

#[component]
fn Brand() -> Element {
    rsx! {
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

#[component]
fn Header() -> Element {
    let app: App = use_context();
    let place = (app.place)();
    let narrow = app.narrow();
    if web::COMPUTER {
        return rsx! { computer::Header {} };
    }
    let searching = place == Place::Search;
    let brand = place.is_music_tab() || matches!(place, Place::Books | Place::Files);
    let title = match &place {
        Place::Artist(_) => "Artist".into(),
        Place::Album(_) => "Album".into(),
        Place::Book(_) => "Audiobook".into(),
        Place::Track(_) => "Track Information".into(),
        Place::Settings => "Preferences".into(),
        Place::Playlist(id) => app.playlist(id).map(|p| p.name).unwrap_or("Playlist".into()),
        _ => String::new(),
    };
    let back = !brand && !searching && (narrow || !matches!(place, Place::Playlist(_)));
    rsx! {
        header { class: "headerbar content-header",
            div { class: "headerbar-start",
                if brand { Brand {} }
                if back {
                    button { class: "btn flat icon", title: "Back", "aria-label": "Back", onclick: move |_| app.go_back(), Icon { name: "chevron-left" } }
                }
            }
            div { class: "headerbar-center",
                if searching { SearchBox {} }
                if !title.is_empty() { span { class: "headerbar-title", "{title}" } }
            }
            div { class: "headerbar-end",
                if !searching {
                    button { class: "btn flat icon", title: "Search", "aria-label": "Search", onclick: move |_| app.go_search(), Icon { name: "search" } }
                }
                if narrow { dialogs::MainMenu {} }
            }
        }
    }
}

#[component]
pub fn SearchBox() -> Element {
    let app: App = use_context();
    let query = app.query.read();
    rsx! {
        div { class: "search-entry",
            Icon { name: "search" }
            input {
                value: "{query}", r#type: "search", placeholder: "Search or paste a link", spellcheck: "false", "enterkeyhint": "search", autocomplete: "off", id: "search",
                "aria-label": "Search music", role: "searchbox",
                onfocus: move |_| {
                    if web::COMPUTER {
                        app.go(Place::Search);
                    }
                },
                oninput: move |e| app.type_query(e.value()),
                onkeydown: move |e| {
                    if e.key() == Key::Enter && !e.is_composing() {
                        e.prevent_default();
                        let query = app.query.peek().clone();
                        app.search(&query);
                    } else if web::COMPUTER && matches!(e.key(), Key::ArrowDown | Key::ArrowUp) && web::focus_one(".android-search-terms button, .android-search-play", e.key() == Key::ArrowUp) {
                        e.prevent_default();
                    }
                },
            }
            button { class: "search-clear", title: "Clear search", "aria-label": "Clear search", style: if query.is_empty() { "visibility: hidden;" } else { "visibility: visible;" },
                onclick: move |_| {
                    app.type_query(String::new());
                    if let Some(input) = web::element("#search") {
                        let _ = input.focus();
                    }
                },
                Icon { name: "x-lg" }
            }
        }
    }
}

#[component]
fn MusicTabs() -> Element {
    let app: App = use_context();
    let selected = match (app.place)() {
        Place::Artist(_) => Place::Artists,
        Place::Album(_) | Place::Playlist(_) => Place::Playlists,
        place => place,
    };
    // Bring the chosen tab into view when it changes, never while a finger scrolls the row
    use_effect(use_reactive!(|selected| {
        let _ = selected;
        if let Some(tab) = web::element(".music-section-tabs [aria-current=page]") {
            if let Some(row) = tab.parent_element() {
                row.set_scroll_left(tab.offset_left() - (row.client_width() - tab.offset_width()) / 2);
            }
        }
    }));
    rsx! {
        nav { class: "music-section-tabs", "aria-label": "Music sections",
            div { class: "toggle-group",
                for (label , place) in [("Home", Place::Home), ("Downloads", Place::Downloads), ("Playlists", Place::Playlists), if web::COMPUTER { ("Tracks", Place::Tracks) } else { ("Artists", Place::Artists) }] {
                    button { key: "{label}", "aria-current": if place == selected { "page" }, "aria-pressed": "{place == selected}", onclick: move |_| app.go(place.clone()), "{label}" }
                }
            }
        }
    }
}

/// Imports and downloads that are under way
#[component]
fn Jobs() -> Element {
    let app: App = use_context();
    rsx! {
        if (app.importing)() {
            div { class: "extra-bar", role: "status", span { "Reading audio metadata…" } }
        }
        if let Some(label) = (app.care.task)() {
            div { class: "extra-bar", role: "status",
                span { "{label}" }
                button { onclick: move |_| app.cancel_task(), "Cancel" }
            }
        }
        if let Some(label) = (app.exporting)() {
            div { class: "extra-bar", role: "status",
                span { "{label}" }
                button { onclick: move |_| app.cancel_export(), "Cancel" }
            }
        }
        for (id , (song , label)) in app.jobs.read().clone() {
            div { class: "extra-bar", key: "{id}", role: "status",
                span { "{song.title} · {label}" }
                button { onclick: move |_| app.cancel_download(&id), "Cancel" }
            }
        }
    }
}

#[component]
fn Tabs() -> Element {
    let app: App = use_context();
    let place = (app.place)();
    let current = |on: bool| on.then_some("page");
    rsx! {
        nav { class: "view-switcher-bar", "aria-label": "Library",
            button { "aria-current": current(place.is_music() || matches!(place, Place::Track(_))), onclick: move |_| app.go_music(), Icon { name: "music-note-beamed" } span { "Music" } }
            button { "aria-current": current(matches!(place, Place::Books | Place::Book(_))), onclick: move |_| app.go(Place::Books), Icon { name: "book" } span { "Books" } }
            button { "aria-current": current(place == Place::Files), onclick: move |_| app.go(Place::Files), Icon { name: "folder2-open" } span { "Files" } }
            button { "aria-current": current(place == Place::Search), onclick: move |_| app.go_search(), Icon { name: "search" } span { "Search" } }
        }
    }
}

/// On a wide screen, such as a phone on its side
#[component]
fn Sidebar() -> Element {
    let mut app: App = use_context();
    let place = (app.place)();
    let current = |on: bool| on.then_some("page");
    rsx! {
        aside { class: "sidebar", "aria-label": "Library",
            header { class: "headerbar sidebar-header",
                span { class: "sidebar-brand", Brand {} }
                dialogs::MainMenu {}
            }
            nav { class: "sidebar-list",
                button { class: "sidebar-row", "aria-current": current(matches!(place, Place::Home | Place::Downloads | Place::Playlists | Place::Albums | Place::Tracks | Place::Album(_) | Place::Playlist(_))), onclick: move |_| app.go(Place::Home), Icon { name: "music-note-beamed" } span { "Music" } }
                button { class: "sidebar-row", "aria-current": current(matches!(place, Place::Artists | Place::Artist(_))), onclick: move |_| app.go(Place::Artists), Icon { name: "mic" } span { "Artists" } }
                button { class: "sidebar-row", "aria-current": current(matches!(place, Place::Books | Place::Book(_))), onclick: move |_| app.go(Place::Books), Icon { name: "headphones" } span { "Audiobooks" } }
                button { class: "sidebar-row", "aria-current": current(place == Place::Files), onclick: move |_| app.go(Place::Files), Icon { name: "folder2-open" } span { "Local files" } }
                div { class: "sidebar-heading",
                    span { "Playlists" }
                    button { class: "btn flat icon small", title: "New playlist", "aria-label": "New playlist", onclick: move |_| app.dialog.set(Some(state::Dialog::NewPlaylist(None))), Icon { name: "plus-lg" } }
                }
                for list in app.all_playlists() {
                    button { class: "sidebar-row", key: "{list.id}", "aria-current": current(place == Place::Playlist(list.id.clone())), onclick: { let id = list.id.clone(); move |_| app.go(Place::Playlist(id.clone())) },
                        Icon { name: if list.id == "favourites" { "heart-fill" } else { "music-note-list" } }
                        span { "{list.name}" }
                        span { class: "sidebar-count", "{list.songs.len()}" }
                    }
                }
            }
        }
    }
}
