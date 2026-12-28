//! Preferences

use crate::care::{DiscordGroup, FoldersGroup, LibraryGroup};
use crate::data;
use crate::parts::*;
use crate::state::App;
use crate::web;
use dioxus::prelude::*;

#[component]
pub fn Settings() -> Element {
    let mut app: App = use_context();
    let mut draft = use_signal(|| app.css.peek().clone());
    let autoplay = app.queue.read().autoplay;
    let output = (app.output)();
    let outputs = std::iter::once((String::new(), "System default".to_string())).chain((app.outputs)());
    let lastfm = (app.lastfm)();
    let connection = match &lastfm.name {
        Some(name) => format!("Connected as {name}") + &if lastfm.error.is_empty() { String::new() } else { format!(" · {}", lastfm.error) },
        None => if lastfm.pending { "Approve in your browser" } else { "Not connected" }.into(),
    };
    let connected = lastfm.name.is_some();
    use_hook(move || app.refresh_settings());
    let (bytes, songs) = (app.cache)();
    let limit = (app.cache_limit)();
    let own: Vec<_> = app.songs.read().iter().filter(|s| !s.book && !s.online).cloned().collect();
    let used: u64 = own.iter().map(|s| s.bytes).sum();
    let searches = app.history.read().len();
    rsx! {
        section { "data-screen-label": "Settings", class: "page prefs-page",
            h1 { class: "title-2 page-title", "Preferences" }
            Group { id: "settings-appearance", title: "Appearance",
                div { class: "boxed-list",
                    div { class: "row",
                        RowText { title: "Style" }
                        Choices { label: "Style", options: vec![("Dark", false), ("Paper", true)], chosen: (app.paper)(), on_choose: move |paper| app.paper.set(paper) }
                    }
                    if web::COMPUTER {
                        div { class: "row",
                            RowText { title: "Navigation", note: "Sidebar or top bar" }
                            Choices { label: "Navigation", options: vec![("Sidebar", false), ("Top bar", true)], chosen: (app.top_bar)(), on_choose: move |top| app.top_bar.set(top) }
                        }
                    }
                    div { class: "row stacked",
                        RowText { title: "Custom CSS", note: "Changes how Timbre looks on this device" }
                        textarea { value: "{draft}", spellcheck: "false", "aria-label": "Custom CSS", class: "code-entry", placeholder: "#shell {{ --color-accent: #7cc6a6; }}", oninput: move |e| draft.set(e.value()) }
                        div { class: "button-row end",
                            button { class: "btn", "data-touch": "1",
                                onclick: move |_| {
                                    draft.set(String::new());
                                    app.css.set(String::new());
                                },
                                "Reset"
                            }
                            button { class: "btn suggested", "data-touch": "1", onclick: move |_| app.css.set(draft.peek().clone()), "Apply" }
                        }
                    }
                }
            }
            Group { id: "settings-sound", title: "Playback",
                div { class: "boxed-list",
                    div { class: "row",
                        RowText { title: "Autoplay", note: if autoplay { "Adds similar music when the queue ends" } else { "Stops when the queue ends" } }
                        Switch { label: "Autoplay", on: autoplay, on_toggle: move |()| app.toggle_autoplay() }
                    }
                }
                div { class: "group-header",
                    h3 { class: "group-title", "Sound Output" }
                    button { class: "btn flat icon small", title: "Refresh devices and connections", "aria-label": "Refresh devices and connections", onclick: move |_| app.refresh_settings(), Icon { name: "arrow-clockwise" } }
                }
                div { class: "boxed-list", role: "radiogroup", "aria-label": "Sound output",
                    for (id , name) in outputs {
                        button { class: "row activatable", role: "radio", "aria-checked": "{id == output}", key: "{id}", onclick: move |_| app.choose_output(id.clone()),
                            RowText { title: name }
                            i { class: "bi bi-check-lg row-check" }
                        }
                    }
                }
            }
            Group { id: "settings-connections", title: "Last.fm",
                div { class: "boxed-list",
                    div { class: "row",
                        i { class: "bi bi-broadcast row-icon", style: if connected { "color: var(--color-accent);" } else { "color: var(--color-neutral-500);" } }
                        RowText { title: "Scrobbling", note: connection }
                        button { class: if connected { "btn" } else { "btn suggested" }, "data-touch": "1", onclick: move |_| app.toggle_lastfm(), if connected { "Disconnect" } else if lastfm.pending { "Finish connection" } else { "Connect" } }
                    }
                }
            }
            if web::COMPUTER { DiscordGroup {} }
            Group { id: "settings-storage", title: "Storage",
                div { class: "boxed-list",
                    div { class: "row stacked",
                        div { class: "row-line",
                            span { class: "row-text",
                                span { class: "row-title", "Offline Cache" }
                                span { class: "row-subtitle numeric", "{megabytes(bytes)} held · {songs} tracks" }
                            }
                            button { class: "btn", disabled: songs == 0,
                                onclick: move |_| app.clear_cache(),
                                "Clear"
                            }
                        }
                        Level { percent: (bytes as f64 / (limit as f64 * 1_048_576.0) * 100.0).min(100.0) }
                        div { class: "row-line",
                            input { r#type: "range", min: "128", max: "4096", step: "128", value: "{limit}", "aria-label": "Cache limit in megabytes", class: "scale", oninput: move |e| app.cache_limit.set(e.value().parse().unwrap_or(limit)) }
                            span { class: "numeric dim-label scale-value", "{limit} MB" }
                        }
                    }
                    section { class: "row stacked saved-song-storage", "aria-label": "Saved song storage",
                        div { class: "row-line",
                            RowText { title: "Saved Songs", note: "{megabytes(used)} · {count(own.len(), \"song\")}" }
                            button { class: "btn flat icon small", title: "Refresh storage", "aria-label": "Refresh storage", onclick: move |_| app.refresh_settings(), Icon { name: "arrow-clockwise" } }
                        }
                        meter { min: "0", max: "{used.max(1)}", value: "{used}", "aria-label": "Storage used by saved songs" }
                    }
                    div { class: "row",
                        RowText { title: "Search History", note: if searches == 0 { "No recent searches".into() } else { format!("{searches} recent {}", if searches == 1 { "search" } else { "searches" }) } }
                        button { class: "btn", disabled: searches == 0, onclick: move |_| app.history.write().clear(), "Clear" }
                    }
                }
            }
            if web::COMPUTER {
                FoldersGroup {}
                LibraryGroup {}
            }
            Group { id: "settings-updates", title: "Updates",
                div { class: "boxed-list",
                    div { class: "row",
                        RowText { title: "Automatic Updates", note: if web::COMPUTER && web::has_core() { app.care.update.read().message.clone() } else { data::update_status() } }
                        button { class: "btn", disabled: app.care.update.read().busy, onclick: move |_| app.check_for_updates(), "Check for Updates" }
                    }
                }
            }
            if web::COMPUTER {
                Group { id: "settings-keyboard", title: "Keyboard Shortcuts",
                    div { class: "boxed-list",
                        for (key , what) in crate::computer::KEYS {
                            div { class: "row shortcut-row", key: "{key}", RowText { title: what } kbd { "{key}" } }
                        }
                    }
                }
            }
            p { class: "dim-label body-text prefs-note",
                if web::COMPUTER { "Music keeps playing when you close the window. To stop, choose Quit Timbre in the menu." } else { "Music keeps playing when you leave Timbre." }
            }
        }
    }
}

#[component]
fn Group(id: &'static str, title: &'static str, children: Element) -> Element {
    rsx! {
        div { class: "pref-group",
            h2 { id, tabindex: "-1", class: "group-title", "{title}" }
            {children}
        }
    }
}

#[component]
pub fn RowText(title: String, #[props(default)] note: String) -> Element {
    rsx! {
        span { class: "row-text",
            span { class: "row-title", "{title}" }
            if !note.is_empty() { span { class: "row-subtitle", "{note}" } }
        }
    }
}
