//! Pieces that several screens use

use crate::data::SongRef;
use crate::state::{App, Popover};
use crate::web;
use dioxus::prelude::*;

pub fn time(seconds: u32) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

pub fn count(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n == 1 { "" } else { "s" })
}

pub fn megabytes(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / 1_048_576.0)
}

/// Joins what is known: "2025 · 5 tracks"
pub fn dots(parts: &[&str]) -> String {
    parts.iter().filter(|p| !p.is_empty()).copied().collect::<Vec<_>>().join(" · ")
}

#[component]
pub fn Icon(name: String) -> Element {
    rsx! { i { class: "bi bi-{name}" } }
}

/// A picture, or a note or person where there is none or it doesn't load
#[component]
pub fn Artwork(src: String, #[props(default)] round: bool, #[props(default)] large_title: Option<String>) -> Element {
    let mut failed = use_signal(String::new);
    let large = large_title.is_some();
    let best = if large { src.replace("/hqdefault.jpg", "/maxresdefault.jpg") } else { src.clone() };
    let shown = if *failed.read() == best { src.clone() } else { best };
    let class = if round { "home-art round" } else { "home-art" };
    rsx! {
        span { class,
            if !shown.is_empty() && *failed.read() != src {
                img { src: "{shown}", alt: large_title.map(|t| t + " artwork").unwrap_or_default(), loading: if large { "eager" } else { "lazy" }, onerror: move |_| failed.set(shown.clone()) }
            } else {
                Icon { name: if round { "person" } else { "music-note-beamed" } }
            }
        }
    }
}

/// The picture on a card or at the top of a page
#[component]
pub fn Cover(src: String, #[props(default = "music-note-beamed")] icon: &'static str) -> Element {
    rsx! {
        if src.is_empty() { Icon { name: icon } } else { img { src: "{src}", alt: "" } }
    }
}

/// A row that scrolls sideways. The edges fade where there is more, and a mouse gets arrows.
#[component]
pub fn Scroller(class: &'static str, #[props(default)] small: bool, #[props(default)] label: Option<&'static str>, children: Element) -> Element {
    let app: App = use_context();
    let mut row = use_signal(|| None::<web_sys::Element>);
    let mut more = use_signal(|| (false, false));
    let _ = (app.width)();
    let check = move || {
        if let Some(row) = &*row.peek() {
            let now = (row.scroll_left() > 4, row.scroll_left() + row.client_width() < row.scroll_width() - 4);
            if *more.peek() != now {
                more.clone().set(now);
            }
        }
    };
    dioxus::core::queue_effect(check);
    let step = move |direction: f64| {
        if let Some(row) = &*row.peek() {
            let options = web_sys::ScrollToOptions::new();
            options.set_left(direction * row.client_width() as f64 * 0.8);
            options.set_behavior(web_sys::ScrollBehavior::Smooth);
            row.scroll_by_with_scroll_to_options(&options);
        }
    };
    let (back, next) = more();
    // Where a mouse went down, how far the row was scrolled then, and whether it moved since
    let mut drag = use_signal(|| None::<(f64, i32, bool)>);
    let dragging = matches!(drag(), Some((_, _, true)));
    rsx! {
        div { class: "scroller", "data-size": if small { "small" }, "data-back": if back { "true" }, "data-next": if next { "true" },
            div {
                "data-dragging": if dragging { "1" },
                onpointerdown: move |e| {
                    if web::COMPUTER && e.pointer_type() == "mouse" && e.trigger_button() == Some(dioxus::html::input_data::MouseButton::Primary) {
                        drag.set(row.peek().as_ref().map(|row| (e.client_coordinates().x, row.scroll_left(), false)));
                    }
                },
                onpointermove: move |e| {
                    let Some((start, left, moved)) = *drag.peek() else { return };
                    if e.held_buttons().is_empty() {
                        return drag.set(None);
                    }
                    let by = e.client_coordinates().x - start;
                    if moved || by.abs() >= 6.0 {
                        if !moved {
                            drag.set(Some((start, left, true)));
                        }
                        if let Some(row) = &*row.peek() {
                            row.set_scroll_left(left - by as i32);
                        }
                    }
                },
                onpointerup: move |_| {
                    if matches!(*drag.peek(), Some((_, _, true))) {
                        app.dragged();
                    }
                    drag.set(None);
                },
                ondragstart: |e| if web::COMPUTER { e.prevent_default() },
                class: "scroller-row {class}", role: if label.is_some() { "group" }, "aria-label": label,
                onmounted: move |event| {
                    row.set(event.data().downcast::<web_sys::Element>().cloned());
                    more.set((false, false));
                    check();
                },
                onscroll: move |_| check(),
                {children}
            }
            if back {
                button { class: "scroller-arrow", "data-side": "back", "aria-label": "Scroll back", title: "Back", onclick: move |_| step(-1.0), Icon { name: "chevron-left" } }
            }
            if next {
                button { class: "scroller-arrow", "data-side": "next", "aria-label": "Scroll forward", title: "More", onclick: move |_| step(1.0), Icon { name: "chevron-right" } }
            }
        }
    }
}

/// A few choices next to each other, of which one is on
#[component]
pub fn Choices<T: Clone + PartialEq + 'static>(label: &'static str, options: Vec<(&'static str, T)>, chosen: T, on_choose: EventHandler<T>, #[props(default)] small: bool) -> Element {
    rsx! {
        div { class: if small { "toggle-group small" } else { "toggle-group" }, role: "group", "aria-label": label,
            for (name , value) in options {
                button { key: "{name}", "aria-pressed": "{value == chosen}", onclick: move |_| on_choose.call(value.clone()), "{name}" }
            }
        }
    }
}

/// "Songs" with See All behind it
#[component]
pub fn Heading(title: String, #[props(default)] action: Option<String>, #[props(default)] on_action: EventHandler<()>, #[props(default)] busy: bool) -> Element {
    rsx! {
        div { class: "search-heading",
            h2 { "{title}" }
            if let Some(action) = action {
                button { disabled: busy, onclick: move |_| on_action.call(()), "{action}" }
            }
        }
    }
}

/// Play next and Enqueue
#[component]
pub fn QueueActions(song: SongRef, #[props(default)] compact: bool, #[props(default)] class: &'static str) -> Element {
    let app: App = use_context();
    let (next, last, title) = (song.clone(), song.clone(), &song.title);
    rsx! {
        span { class: if compact { "track-queue-actions compact" } else { "track-queue-actions" },
            button { class: "queue-play-next", title: "Play next: {title}", "aria-label": "Play next: {title}", onclick: move |_| app.play_next(&next),
                Icon { name: "skip-end" }
                if !compact { "Play next" }
            }
            button { class, title: "Enqueue {title}", "aria-label": "Enqueue {title}", onclick: move |_| app.enqueue(&last),
                Icon { name: "plus-lg" }
                if !compact { "Enqueue" }
            }
        }
    }
}

/// A song as search, artist pages and online albums show it
#[component]
pub fn SongRow(
    song: SongRef,
    #[props(default)] title: Option<Element>,
    owned: bool,
    #[props(default)] number: Option<usize>,
    on_play: EventHandler<()>,
) -> Element {
    let app: App = use_context();
    let current = app.queue.read().current().is_some_and(|s| s.id == song.id);
    let (held, right, more) = (song.clone(), song.clone(), song.clone());
    rsx! {
        div { class: "android-search-row", "data-current": "{current}", oncontextmenu: move |e| song_menu(app, &e, &right),
            button { class: "android-search-play", onpointerdown: move |e| app.press(&e, &held),
                onclick: move |_| {
                    if app.is_tap() {
                        on_play.call(())
                    }
                },
                if let Some(number) = number {
                    span { class: "song-number", "{number}" }
                } else {
                    Artwork { src: "{song.artwork}" }
                }
                span {
                    strong {
                        if let Some(title) = title { {title} } else { "{song.title}" }
                    }
                    small {
                        if owned {
                            i { class: "bi bi-check-circle-fill", title: "In your library", "aria-label": "In your library" }
                        }
                        "{song.artist}"
                        if number.is_none() && !song.album.is_empty() { " · {song.album}" }
                    }
                }
            }
            span { class: "search-time",
                if song.seconds > 0 { {time(song.seconds)} }
            }
            button { class: "android-search-actions", "aria-label": "Song actions: {song.title}",
                onclick: move |e| {
                    e.stop_propagation();
                    let at = e.client_coordinates();
                    app.open_song_menu(more.clone(), at.x, at.y);
                    app.is_tap();
                },
                Icon { name: "three-dots" }
            }
        }
    }
}

/// Right-click, or what a phone makes of holding a finger still
pub fn song_menu(app: App, event: &MouseEvent, song: &SongRef) {
    event.prevent_default();
    event.stop_propagation();
    let at = event.client_coordinates();
    app.open_song_menu(song.clone(), at.x, at.y);
}

/// The middle of a track row: what differs is given as children
#[component]
pub fn TrackRow(song: SongRef, actions: Vec<MenuAction>, #[props(default)] dragging: bool, #[props(default)] drop: Option<&'static str>, children: Element) -> Element {
    let app: App = use_context();
    let current = app.queue.read().current().is_some_and(|s| s.id == song.id);
    let open = *app.popover.read() == Some(Popover::Row(song.id.clone()));
    let (held, right, played, id) = (song.clone(), song.clone(), song.clone(), song.id.clone());
    rsx! {
        div { class: "row track-row activatable", "data-song-press": "true", "data-current": "{current}", "data-dragging": if dragging { "true" }, "data-drop": drop,
            onpointerdown: move |e| app.press(&e, &held),
            oncontextmenu: move |e| song_menu(app, &e, &right),
            onclick: move |_| {
                if app.is_tap() {
                    app.play_with_its_album(&played);
                }
            },
            {children}
            button { class: "btn flat icon", title: "More", "aria-label": "More", "aria-expanded": "{open}",
                onpointerdown: |e| e.stop_propagation(),
                onclick: move |e| {
                    e.stop_propagation();
                    app.toggle_popover(Popover::Row(id.clone()));
                },
                Icon { name: "three-dots" }
            }
            if open {
                div { class: "popover menu row-menu", "data-menu": "1", role: "menu", onpointerdown: |e| e.stop_propagation(), onclick: |e| e.stop_propagation(),
                    for action in actions {
                        button { key: "{action.label}", class: "menu-item", role: "menuitem",
                            onclick: move |_| {
                                app.close_menus();
                                action.run.call(());
                            },
                            Icon { name: action.icon }
                            span { "{action.label}" }
                        }
                    }
                }
            }
        }
    }
}

#[derive(Clone, PartialEq)]
pub struct MenuAction {
    pub label: &'static str,
    pub icon: &'static str,
    pub run: Callback<()>,
}

pub fn action(label: &'static str, icon: &'static str, run: impl Fn() + 'static) -> MenuAction {
    MenuAction { label, icon, run: Callback::new(move |()| run()) }
}

/// How far a song is, to tap on
#[component]
pub fn Seek(#[props(default)] large: bool) -> Element {
    let app: App = use_context();
    let seconds = app.queue.read().current().map_or(0, |s| s.seconds);
    let percent = if seconds > 0 { ((app.elapsed)() as f64 / seconds as f64 * 100.0).min(100.0) } else { 0.0 };
    rsx! {
        div { class: if large { "seek large" } else { "seek" }, role: "slider", "aria-label": "Seek", "aria-valuemin": "0", "aria-valuemax": "100", "aria-valuenow": "{percent}",
            onclick: move |event| {
                let Some(bar) = web::element(if large { ".seek.large" } else { ".seek" }) else { return };
                let area = bar.get_bounding_client_rect();
                let part = (event.client_coordinates().x - area.left()) / area.width();
                app.seek((part.clamp(0.0, 1.0) * seconds as f64) as u32);
            },
            span { class: "seek-trough" }
            span { class: "seek-fill", style: "width: {percent}%;" }
            span { class: "seek-knob", style: "left: {percent}%;" }
        }
    }
}

/// How much of a book or the storage is used
#[component]
pub fn Level(percent: f64, #[props(default)] done: Option<bool>) -> Element {
    rsx! {
        span { class: "level-bar", "data-done": done.map(|d| d.to_string()), span { style: "width: {percent}%;" } }
    }
}

#[component]
pub fn Switch(label: &'static str, on: bool, on_toggle: EventHandler<()>) -> Element {
    rsx! {
        button { class: "switch", role: "switch", "aria-checked": "{on}", "aria-label": label, "data-switch": "1", onclick: move |_| on_toggle.call(()), span {} }
    }
}
