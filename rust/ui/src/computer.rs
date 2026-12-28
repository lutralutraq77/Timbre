//! What only a computer has: keys, a mouse that drags, and a header with room for the search box

use crate::parts::Icon;
use crate::state::{App, Place, Popover};
use crate::{dialogs, web, SearchBox};
use dioxus::prelude::*;
use wasm_bindgen::{closure::Closure, JsCast};

/// Key and what it does, as the settings list them
pub const KEYS: [(&str, &str); 13] = [
    ("Ctrl+K or /", "Search"),
    ("Space", "Play or pause"),
    ("← →", "Previous or next song"),
    ("↑ ↓", "Volume up or down"),
    ("S", "Shuffle"),
    ("R", "Repeat"),
    ("F", "Favourite the current song"),
    ("Q", "Queue"),
    ("N", "Now playing"),
    ("F10", "Main menu"),
    ("Ctrl+,", "Preferences"),
    ("Ctrl+Q", "Quit Timbre"),
    ("Esc", "Close menus and overlays"),
];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Act {
    Close,
    Search,
    Menu,
    Preferences,
    Quit,
    Toggle,
    Next,
    Previous,
    Louder,
    Quieter,
    Shuffle,
    Repeat,
    Favourite,
    Queue,
    NowPlaying,
}

/// What a key means. `typing`: in a text field. `busy`: on a button or in a dialog, which want most keys for themselves.
fn meaning(key: &str, control: bool, typing: bool, busy: bool) -> Option<Act> {
    let small = key.to_lowercase();
    match (small.as_str(), control) {
        ("escape", _) => return Some(Act::Close),
        ("k", true) => return Some(Act::Search),
        ("/", _) if !typing => return Some(Act::Search),
        ("f10", _) => return Some(Act::Menu),
        (",", true) => return Some(Act::Preferences),
        ("q", true) => return Some(Act::Quit),
        _ => {}
    }
    if typing || busy || control {
        return None;
    }
    Some(match small.as_str() {
        " " => Act::Toggle,
        "arrowright" => Act::Next,
        "arrowleft" => Act::Previous,
        "arrowup" => Act::Louder,
        "arrowdown" => Act::Quieter,
        "s" => Act::Shuffle,
        "r" => Act::Repeat,
        "f" => Act::Favourite,
        "q" => Act::Queue,
        "n" => Act::NowPlaying,
        _ => return None,
    })
}

fn act(mut app: App, act: Act) {
    match act {
        Act::Close => {
            app.close_menus();
            app.now_open.set(false);
            app.dialog.set(None);
        }
        Act::Search => app.go_search(),
        Act::Menu => app.toggle_popover(Popover::Main),
        Act::Preferences => app.go(Place::Settings),
        Act::Quit => app.quit(),
        Act::Toggle => app.toggle(),
        Act::Next => app.next(),
        Act::Previous => app.previous(),
        Act::Louder => app.set_volume((*app.volume.peek() + 5).min(100)),
        Act::Quieter => app.set_volume(app.volume.peek().saturating_sub(5)),
        Act::Shuffle => app.toggle_shuffle(),
        Act::Repeat => app.cycle_repeat(),
        Act::Favourite => {
            if let Some(song) = app.current() {
                app.toggle_favourite(&song);
            }
        }
        Act::Queue => app.toggle_popover(Popover::Queue),
        Act::NowPlaying => app.now_open.toggle(),
    }
}

/// Call once
pub fn listen_for_keys(app: App) {
    let runtime = dioxus::core::Runtime::current();
    let pressed = Closure::<dyn FnMut(web_sys::KeyboardEvent)>::new(move |event: web_sys::KeyboardEvent| {
        if event.default_prevented() || event.alt_key() {
            return;
        }
        let on = event.target().and_then(|target| target.dyn_into::<web_sys::Element>().ok()).map(|element| element.tag_name().to_uppercase()).unwrap_or_default();
        let typing = matches!(on.as_str(), "INPUT" | "TEXTAREA" | "SELECT");
        let _guard = dioxus::core::RuntimeGuard::new(runtime.clone());
        dioxus::core::Runtime::current().in_scope(ScopeId::ROOT, || {
            let busy = on == "BUTTON" || app.dialog.peek().is_some();
            if let Some(what) = meaning(&event.key(), event.ctrl_key() || event.meta_key(), typing, busy) {
                if what != Act::Close {
                    event.prevent_default();
                }
                act(app, what);
            }
        });
    });
    let _ = web::window().add_event_listener_with_callback("keydown", pressed.as_ref().unchecked_ref());
    pressed.forget();
}

/// The menu's entry leads to their list in the settings
pub fn show_keys(app: App) {
    app.go(Place::Settings);
    dioxus::core::spawn_forever(async {
        web::sleep(0).await;
        if let Some(keys) = web::element("#settings-keyboard") {
            keys.scroll_into_view();
            let _ = keys.focus();
        }
    });
}

#[component]
pub fn Header() -> Element {
    let app: App = use_context();
    let place = (app.place)();
    let narrow = app.narrow();
    let top_bar = (app.top_bar)();
    let back = match place {
        Place::Album(_) | Place::Artist(_) | Place::Book(_) | Place::Track(_) | Place::Settings => true,
        Place::Playlist(_) => narrow || top_bar,
        _ => false,
    };
    rsx! {
        header { class: "headerbar content-header",
            div { class: "headerbar-start",
                if back {
                    button { class: "btn flat icon", title: "Back", "aria-label": "Back", onclick: move |_| app.go_back(), Icon { name: "chevron-left" } }
                }
                if top_bar && !narrow { Views {} }
            }
            div { class: "headerbar-center", SearchBox {} }
            div { class: "headerbar-end",
                if narrow || top_bar { dialogs::MainMenu {} }
            }
        }
    }
}

/// The sidebar's first entries, in the header
#[component]
fn Views() -> Element {
    let app: App = use_context();
    let place = (app.place)();
    let views = [
        ("Music", "music-note-beamed", Place::Home, place.is_music() && !matches!(place, Place::Artists | Place::Artist(_))),
        ("Artists", "mic", Place::Artists, matches!(place, Place::Artists | Place::Artist(_))),
        ("Audiobooks", "headphones", Place::Books, matches!(place, Place::Books | Place::Book(_))),
        ("Local files", "folder2-open", Place::Files, place == Place::Files),
    ];
    rsx! {
        nav { class: "toggle-group view-switcher", "aria-label": "Library",
            for (label , icon , to , on) in views {
                button { key: "{label}", "aria-pressed": "{on}", onclick: move |_| app.go(to.clone()), Icon { name: icon } span { "{label}" } }
            }
        }
    }
}

/// A list of songs in the user's own order. A mouse drags them to another place.
#[component]
pub fn Draggable(list: String, length: usize, children: Element) -> Element {
    const ROWS: &str = ".playlist-rows .track-row";
    let app: App = use_context();
    let mut drag: Drag = use_context_provider(|| Drag { held: Signal::new(None), from: Signal::new(None), to: Signal::new(None) });
    let mut end = move || {
        drag.held.set(None);
        drag.from.set(None);
        drag.to.set(None);
    };
    rsx! {
        div { class: "boxed-list track-list playlist-rows",
            onpointerdown: move |e| {
                if e.pointer_type() == "mouse" && e.trigger_button() == Some(dioxus::html::input_data::MouseButton::Primary) {
                    let y = e.client_coordinates().y;
                    drag.held.set(Some((web::row_at(ROWS, y), y)));
                }
            },
            onpointermove: move |e| {
                let Some((row, start)) = *drag.held.peek() else { return };
                // The button came up somewhere outside the window
                if e.held_buttons().is_empty() {
                    return end();
                }
                let y = e.client_coordinates().y;
                if drag.from.peek().is_none() && (y - start).abs() > 6.0 && row < length {
                    drag.from.set(Some(row));
                }
                let to = web::gap_at(ROWS, y);
                if drag.from.peek().is_some() && *drag.to.peek() != Some(to) {
                    drag.to.set(Some(to));
                }
            },
            onpointerup: move |_| {
                let (from, to) = (*drag.from.peek(), *drag.to.peek());
                if let (Some(from), Some(to)) = (from, to) {
                    app.dragged();
                    app.move_in_playlist(&list, from, if to > from { to - 1 } else { to });
                }
                end();
            },
            onpointercancel: move |_| end(),
            ondragstart: |e| e.prevent_default(),
            {children}
        }
    }
}

/// The row under the mouse while it is dragged
#[derive(Clone, Copy)]
pub struct Drag {
    /// Where the button went down: the row, and the height on the screen
    held: Signal<Option<(usize, f64)>>,
    from: Signal<Option<usize>>,
    /// The gap it would go to
    to: Signal<Option<usize>>,
}

impl Drag {
    /// Whether this row is dragged, and the side of it where the dragged one would go
    pub fn look(self, row: usize, length: usize) -> (bool, Option<&'static str>) {
        let to = (self.from)().and((self.to)());
        let side = if to == Some(row) { Some("before") } else { (to == Some(length) && row + 1 == length).then_some("after") };
        ((self.from)() == Some(row), side)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_do_what_the_settings_say() {
        let plain = |key| meaning(key, false, false, false);
        assert_eq!([" ", "ArrowRight", "ArrowLeft", "ArrowUp", "ArrowDown"].map(plain), [Act::Toggle, Act::Next, Act::Previous, Act::Louder, Act::Quieter].map(Some));
        assert_eq!(["s", "R", "f", "q", "n", "/", "F10"].map(plain), [Act::Shuffle, Act::Repeat, Act::Favourite, Act::Queue, Act::NowPlaying, Act::Search, Act::Menu].map(Some));
        assert_eq!(["k", "q", ","].map(|key| meaning(key, true, true, true)), [Act::Search, Act::Quit, Act::Preferences].map(Some));
        assert_eq!(meaning("s", true, false, false), None);
    }

    #[test]
    fn a_text_field_keeps_its_letters() {
        assert_eq!([" ", "s", "/", "ArrowUp"].map(|key| meaning(key, false, true, false)), [None; 4]);
        assert_eq!(meaning("Escape", false, true, false), Some(Act::Close));
        // Space presses the button that is chosen
        assert_eq!(meaning(" ", false, false, true), None);
    }
}
