//! The bar at the bottom, Now Playing, the queue and the sleep timer

use crate::data::SongRef;
use crate::music::{bitrate, size_or, Property};
use crate::parts::*;
use crate::state::{App, Popover, Sleep};
use dioxus::prelude::*;
use timbre_library::Repeat;

fn titles(app: App) -> (String, String) {
    let queue = app.queue.read();
    let Some(song) = queue.current() else { return ("Nothing playing".into(), String::new()) };
    let title = if (app.loading)() { "Loading…".into() } else { song.title.clone() };
    (title, format!("{} — {}", song.artist, song.album_name()))
}

#[component]
fn PlayButton() -> Element {
    let app: App = use_context();
    let playing = (app.playing)();
    rsx! {
        button { class: "btn circular suggested play-button", title: "Play/pause", "aria-label": if playing { "Pause" } else { "Play" }, onclick: move |_| app.toggle(),
            Icon { name: if playing { "pause-fill" } else { "play-fill" } }
        }
    }
}

#[component]
fn ShuffleButton(class: &'static str) -> Element {
    let app: App = use_context();
    let shuffle = app.queue.read().shuffle;
    rsx! {
        button { class, title: "Shuffle", "aria-label": "Shuffle", "aria-pressed": "{shuffle}", "data-active": "{shuffle}", onclick: move |_| app.toggle_shuffle(), Icon { name: "shuffle" } }
    }
}

#[component]
fn RepeatButton(class: &'static str) -> Element {
    let app: App = use_context();
    let repeat = app.queue.read().repeat;
    let title = match repeat {
        Repeat::Off => "Repeat off",
        Repeat::All => "Repeat all",
        Repeat::One => "Repeat one",
    };
    rsx! {
        button { class, title, "aria-label": title, "aria-pressed": "{repeat != Repeat::Off}", "data-active": "{repeat != Repeat::Off}", onclick: move |_| app.cycle_repeat(),
            Icon { name: if repeat == Repeat::One { "repeat-1" } else { "repeat" } }
        }
    }
}

#[component]
fn Time(#[props(default)] left: bool) -> Element {
    let app: App = use_context();
    let total = app.queue.read().current().map_or(0, |s| s.seconds);
    if left && total == 0 {
        return rsx! { "—" };
    }
    let seconds = if left { total.saturating_sub((app.elapsed)()) } else { (app.elapsed)() };
    rsx! { {time(seconds)} }
}

#[component]
pub fn PlayerBar() -> Element {
    let mut app: App = use_context();
    let narrow = app.narrow();
    let (title, artist) = titles(app);
    let song = app.queue.read().current().cloned();
    let favourite = song.as_ref().is_some_and(|s| app.is_favourite(s));
    let artwork = song.as_ref().map(|s| s.artwork.clone()).unwrap_or_default();
    let total = song.as_ref().map_or("—".into(), |s| time(s.seconds));
    rsx! {
        footer { "data-bar": "1", class: "player-bar",
            div { class: "player-track",
                div { class: "player-art", onclick: move |_| app.now_open.set(true),
                    if artwork.is_empty() { Icon { name: "music-note-beamed" } } else { img { src: "{artwork}", alt: "", class: "art-real" } }
                }
                button { class: "player-text", title: "Now playing", "aria-label": "Open now playing", onclick: move |_| app.now_open.set(true),
                    span { class: "player-title", "{title}" }
                    span { class: "player-subtitle", "{artist}" }
                }
                button { class: "btn flat icon", title: "Favourite", "aria-label": "Favourite", "aria-pressed": "{favourite}", "data-active": "{favourite}",
                    onclick: move |_| {
                        if let Some(song) = &song {
                            app.toggle_favourite(song);
                        }
                    },
                    Icon { name: if favourite { "heart-fill" } else { "heart" } }
                }
                if !(app.now_open)() { PhoneSleep {} }
            }
            div { "data-transport": "1", class: "player-transport",
                div { class: "transport-buttons",
                    if !narrow { ShuffleButton { class: "btn flat icon" } }
                    button { class: "btn flat icon", title: "Previous", "aria-label": "Previous", onclick: move |_| app.previous(), Icon { name: "skip-start-fill" } }
                    PlayButton {}
                    button { class: "btn flat icon", title: "Next", "aria-label": "Next", onclick: move |_| app.next(), Icon { name: "skip-end-fill" } }
                    if !narrow { RepeatButton { class: "btn flat icon" } }
                }
                div { class: "seek-row",
                    if !narrow { span { class: "time numeric", Time {} } }
                    Seek {}
                    if !narrow { span { class: "time numeric", "{total}" } }
                }
            }
            if !narrow { PlayerEnd {} }
        }
    }
}

/// On a wide screen: download, sleep timer, volume and queue
#[component]
fn PlayerEnd() -> Element {
    let app: App = use_context();
    let queue = app.queue.read().clone();
    let popover = (app.popover)();
    let queue_open = popover == Some(Popover::Queue);
    let sleep_open = matches!(popover, Some(Popover::Sleep { .. }));
    let volume = (app.volume)();
    let heading = if queue.songs.is_empty() { "The queue is empty".into() } else { format!("Up Next · {} of {}", queue.at + 1, queue.songs.len()) };
    rsx! {
        div { class: "player-end",
            NowDownload { compact: true }
            div { class: "popover-anchor", onclick: |e| e.stop_propagation(),
                button { "data-menu": "1", class: "btn flat sleep-button", title: "Sleep timer", "aria-label": "Sleep timer", "aria-expanded": "{sleep_open}", "data-active": "{(app.sleep)() != Sleep::Off}",
                    onclick: move |_| toggle_sleep(app),
                    Icon { name: "moon" }
                    span { class: "numeric", {sleep_label(app)} }
                }
                if let Some(Popover::Sleep { custom }) = popover {
                    div { "data-menu": "1", class: "popover menu up end", role: "menu", "aria-label": "Sleep timer",
                        for (label , sleep) in sleep_options(app) {
                            button { key: "{label}", class: "menu-item", role: "menuitemradio", "aria-checked": "{is_chosen(app, sleep, custom)}", onclick: move |_| choose_sleep(app, sleep),
                                span { "{label}" }
                                i { class: "bi bi-check-lg menu-check" }
                            }
                        }
                        if custom { CustomSleep { menu: true } }
                    }
                }
            }
            div { class: "volume",
                i { class: if volume == 0 { "bi bi-volume-mute dim-label" } else if volume < 45 { "bi bi-volume-down dim-label" } else { "bi bi-volume-up dim-label" }, "aria-hidden": "true" }
                input { r#type: "range", min: "0", max: "100", value: "{volume}", "aria-label": "Volume", class: "scale", title: "Volume {volume}%",
                    oninput: move |e| app.set_volume(e.value().parse().unwrap_or(volume)),
                }
            }
            div { class: "popover-anchor", onclick: |e| e.stop_propagation(),
                button { "data-menu": "1", class: "btn flat icon", title: "Queue", "aria-label": "Queue", "aria-expanded": "{queue_open}", "data-active": "{queue_open}", onclick: move |_| app.toggle_popover(Popover::Queue), Icon { name: "list-ul" } }
                if queue_open {
                    div { "data-menu": "1", class: "popover up end queue-popover", "aria-label": "Up next",
                        div { class: "popover-heading", "{heading}" }
                        div { class: "queue-list",
                            for (index , song) in queue.songs.iter().cloned().enumerate() {
                                div { class: "queue-row", key: "{index}{song.id}", "data-current": "{index == queue.at}",
                                    button { class: "queue-play", onclick: move |_| app.play_at(index),
                                        span { class: "row-title", "{song.title}" }
                                        span { class: "row-subtitle", "{song.artist}" }
                                    }
                                    span { class: "numeric dim-label", {time(song.seconds)} }
                                    button { class: "btn flat icon small", disabled: index == queue.at, title: "Remove from queue", "aria-label": "Remove {song.title} from queue", onclick: move |_| app.remove_at(index), Icon { name: "x-lg" } }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

// Sleep timer

fn toggle_sleep(app: App) {
    let open = matches!(*app.popover.peek(), Some(Popover::Sleep { .. }));
    if open { app.close_menus() } else { app.toggle_popover(Popover::Sleep { custom: false }) }
}

fn sleep_label(app: App) -> String {
    match (app.sleep)() {
        Sleep::Off => String::new(),
        Sleep::In(left, _) => time(left),
        Sleep::AtEnd => app.unit().into(),
    }
}

/// `None` is for a time you type yourself
fn sleep_options(app: App) -> Vec<(String, Option<Sleep>)> {
    let minutes = |n: u32| Some(Sleep::In(n * 60, n));
    vec![
        ("Off".into(), Some(Sleep::Off)),
        ("15 minutes".into(), minutes(15)),
        ("30 minutes".into(), minutes(30)),
        ("45 minutes".into(), minutes(45)),
        ("1 hour".into(), minutes(60)),
        (format!("Stop at the end of this {}", app.unit()), Some(Sleep::AtEnd)),
        ("Custom…".into(), None),
    ]
}

fn is_chosen(app: App, option: Option<Sleep>, custom: bool) -> bool {
    match (option, (app.sleep)()) {
        (None, _) => custom,
        (Some(Sleep::In(_, a)), Sleep::In(_, b)) => a == b,
        (Some(option), now) => option == now,
    }
}

fn choose_sleep(mut app: App, option: Option<Sleep>) {
    match option {
        Some(sleep) => app.set_sleep(sleep),
        None => {
            let custom = matches!(*app.popover.peek(), Some(Popover::Sleep { custom: true }));
            app.popover.set(Some(Popover::Sleep { custom: !custom }));
        }
    }
}

#[component]
fn CustomSleep(#[props(default)] menu: bool) -> Element {
    let app: App = use_context();
    let mut minutes = use_signal(|| "20".to_string());
    let set = move |event: FormEvent| {
        event.prevent_default();
        let minutes = minutes.peek().parse::<f64>().unwrap_or(0.0).round().clamp(1.0, 600.0) as u32;
        app.set_sleep(Sleep::In(minutes * 60, minutes));
    };
    rsx! {
        form { class: if menu { "menu-form" }, onsubmit: set,
            input { class: if menu { "entry numeric" }, "aria-label": "Minutes", r#type: "number", min: "1", max: "600", value: "{minutes}", oninput: move |e| minutes.set(e.value()) }
            if menu {
                span { class: "dim-label", "min" }
                button { r#type: "submit", class: "btn suggested", "Set" }
            } else {
                button { r#type: "submit", "Set timer" }
            }
        }
    }
}

#[component]
fn PhoneSleep() -> Element {
    let app: App = use_context();
    let label = sleep_label(app);
    let on = !label.is_empty();
    let title = if on { format!("Sleep timer · {label}") } else { "Sleep timer".into() };
    let popover = (app.popover)();
    let open = matches!(popover, Some(Popover::Sleep { .. }));
    rsx! {
        div { class: "mobile-sleep", "data-menu": "1", onclick: |e| e.stop_propagation(),
            button { class: "mobile-sleep-toggle", "aria-label": "Sleep timer", title: "{title}", "data-active": "{on}", "aria-expanded": "{open}", onclick: move |_| toggle_sleep(app),
                Icon { name: "moon" }
                span { class: "mobile-sleep-label", " {title}" }
            }
            if let Some(Popover::Sleep { custom }) = popover {
                div { class: "mobile-sleep-options", "aria-label": "Sleep timer options",
                    for (label , sleep) in sleep_options(app) {
                        button { key: "{label}", onclick: move |_| choose_sleep(app, sleep), "{label}" }
                    }
                    if custom { CustomSleep {} }
                }
            }
        }
    }
}

#[component]
fn NowDownload(#[props(default)] compact: bool) -> Element {
    let app: App = use_context();
    let Some(song) = app.queue.read().current().filter(|s| s.online).cloned() else { return rsx! {} };
    let job = app.jobs.read().get(&song.id).map(|j| j.1.clone());
    let title = job.as_ref().map_or(format!("Download {}", song.title), |job| format!("{} · {job}", song.title));
    let busy = job.is_some();
    rsx! {
        button { class: if compact { "now-download compact" } else { "now-download" }, title: "{title}", "aria-label": "{title}", disabled: busy, onclick: move |_| app.download(&song),
            Icon { name: if busy { "hourglass-split" } else { "download" } }
            if !compact { span { {job.unwrap_or("Download song".into())} } }
        }
    }
}

// Now Playing

#[component]
pub fn NowPlaying() -> Element {
    let mut app: App = use_context();
    let (title, artist) = titles(app);
    let song = app.queue.read().current().cloned();
    let at = app.queue.read().at;
    let (artwork, name) = song.as_ref().map(|s| (s.artwork.clone(), s.title.clone())).unwrap_or_default();
    rsx! {
        div { class: "now-playing-screen", "data-menu": "1", role: "dialog", "aria-label": "Now playing", onclick: |e| e.stop_propagation(),
            header { class: "headerbar",
                div { class: "headerbar-start",
                    button { class: "btn flat icon", title: "Back to library", "aria-label": "Back to library", onclick: move |_| app.now_open.set(false), Icon { name: "chevron-down" } }
                }
                div { class: "headerbar-center", span { class: "headerbar-title", "Now Playing" } }
                div { class: "headerbar-end",
                    if song.is_some() {
                        button { class: "btn flat icon", title: "Reload song", "aria-label": "Reload song", onclick: move |_| app.play_at(at), Icon { name: "arrow-clockwise" } }
                    }
                }
            }
            div { class: "now-playing-body", style: if app.narrow() { "grid-template-columns: 1fr;" } else { "grid-template-columns: minmax(300px, 40%) 1fr;" },
                div { class: "now-playing-art", Artwork { src: artwork, large_title: name } }
                div { class: "now-playing-info",
                    h2 { class: "now-title", "{title}" }
                    div { class: "hero-subtitle", "{artist}" }
                    div { "data-now-controls": "1", class: "now-controls",
                        Seek { large: true }
                        div { class: "now-times numeric",
                            span { Time {} }
                            span { "-" Time { left: true } }
                        }
                        div { class: "now-playing-transport",
                            ShuffleButton { class: "btn flat circular now-choice" }
                            button { class: "btn flat circular", title: "Previous", "aria-label": "Previous", onclick: move |_| app.previous(), Icon { name: "skip-start-fill" } }
                            PlayButton {}
                            button { class: "btn flat circular", title: "Next", "aria-label": "Next", onclick: move |_| app.next(), Icon { name: "skip-end-fill" } }
                            RepeatButton { class: "btn flat circular now-choice" }
                        }
                        PhoneSleep {}
                        NowDownload {}
                        QueueList {}
                    }
                    if let Some(song) = song { FileDetails { song } }
                }
            }
        }
    }
}

#[component]
fn QueueList() -> Element {
    let app: App = use_context();
    let queue = app.queue.read().clone();
    rsx! {
        section { class: "now-playing-queue", "aria-label": "Playback queue",
            div { class: "now-queue-heading",
                h3 { "Queue" }
                span { if queue.songs.is_empty() { "No songs queued" } else { "{queue.at + 1} of {queue.songs.len()}" } }
            }
            div { class: "now-queue-list",
                for (index , song) in queue.songs.iter().cloned().enumerate() {
                    QueueRow { key: "{song.id}-{index}", song, index, current: index == queue.at }
                }
            }
        }
    }
}

#[component]
fn QueueRow(song: SongRef, index: usize, current: bool) -> Element {
    let app: App = use_context();
    let (held, right) = (song.clone(), song.clone());
    rsx! {
        div { class: "now-queue-row", "data-current": "{current}", oncontextmenu: move |e| song_menu(app, &e, &right),
            button { class: "now-queue-play", "aria-current": if current { "true" }, "aria-label": "Play {song.title}", onpointerdown: move |e| app.press(&e, &held),
                onclick: move |_| {
                    if app.is_tap() {
                        app.play_at(index);
                    }
                },
                Artwork { src: "{song.artwork}" }
                span { class: "now-queue-meta",
                    strong { "{song.title}" }
                    small { if current { "Now playing · " } "{song.artist}" }
                }
                span { class: "now-queue-duration", {time(song.seconds)} }
            }
            button { class: "now-queue-remove", disabled: current, title: if current { "The current song stays in the queue" } else { "Remove from queue" }, "aria-label": "Remove {song.title} from queue", onclick: move |_| app.remove_at(index), Icon { name: "x-lg" } }
        }
    }
}

#[component]
fn FileDetails(song: SongRef) -> Element {
    let mut open = use_signal(|| false);
    let details = [
        ("Format", song.format_name().to_string()),
        ("Duration", time(song.seconds)),
        ("Delivery", if song.online { "YouTube Music" } else { "Local file" }.into()),
        ("Bitrate", bitrate(&song)),
        ("Size", size_or(&song, "Not reported")),
    ];
    rsx! {
        div { class: "boxed-list file-details",
            button { class: "row activatable", "aria-expanded": "{open}", onclick: move |_| open.toggle(),
                span { class: "row-text", span { class: "row-title", "File Details" } }
                i { class: if open() { "bi bi-chevron-down dim-label" } else { "bi bi-chevron-right dim-label" } }
            }
            if open() {
                for (name , value) in details { Property { key: "{name}", name, value } }
            }
        }
    }
}
