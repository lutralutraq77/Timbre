//! Questions, the song menu and the short messages

use crate::parts::*;
use crate::settings::RowText;
use crate::state::{App, Dialog, Popover, SongMenu};
use crate::{data::SongRef, web};
use dioxus::prelude::*;
use std::collections::HashSet;

/// What a held song offers
#[component]
pub fn SongMenuPopup(menu: SongMenu) -> Element {
    let mut app: App = use_context();
    let song = menu.song;
    let favourite = app.is_favourite(&song);
    let mut run = move |act: &dyn Fn(App)| {
        app.song_menu.set(None);
        act(app);
    };
    // The menu is only as tall as it needs to be once it is there, so it moves up if it doesn't fit
    let mut top = use_signal(|| menu.y);
    use_effect(move || {
        if let Some(menu) = web::element(".track-context-menu") {
            let area = menu.get_bounding_client_rect();
            if area.bottom() > web::height() - 8.0 {
                top.set((web::height() - area.height() - 8.0).max(8.0));
            }
            if let Ok(Some(first)) = menu.query_selector("button") {
                let _ = wasm_bindgen::JsCast::unchecked_into::<web_sys::HtmlElement>(first).focus();
            }
        }
    });
    let each = |label: &'static str, icon: &'static str, act: fn(App, &SongRef)| (label, icon, song.clone(), act);
    let mut items = vec![];
    // On a computer, a download is a file of the user, in a folder of the user
    if song.downloaded && !web::COMPUTER {
        items.push(each("Delete download…", "trash", |mut app, song| app.dialog.set(Some(Dialog::DeleteDownload(song.clone())))));
    }
    items.push(each("Play now", "play-fill", |app, song| app.play(vec![song.clone()], 0)));
    items.push(if favourite { each("Remove favourite", "heart-fill", |app, song| app.toggle_favourite(song)) } else { each("Favourite", "heart", |app, song| app.toggle_favourite(song)) });
    items.push(each("Play next", "skip-end", |app, song| app.play_next(song)));
    items.push(each("Enqueue", "plus-lg", |app, song| app.enqueue(song)));
    items.push(each("Add to playlist…", "music-note-list", |mut app, song| app.dialog.set(Some(Dialog::AddToPlaylist(song.clone())))));
    if web::COMPUTER && !song.online && !song.book {
        items.push(each("Edit tags…", "pencil", |mut app, song| app.dialog.set(Some(Dialog::Tags(song.clone())))));
    }
    if song.online {
        items.push(each("Download", "download", |app, song| app.download(song)));
    }
    rsx! {
        div { "data-menu": "true", class: "track-context-menu", role: "menu", "aria-label": "Song actions: {song.title}", style: "left: {menu.x}px; top: {top}px;",
            onkeydown: move |e| {
                let step = match e.key() {
                    Key::ArrowDown => web::Step::Down,
                    Key::ArrowUp => web::Step::Up,
                    Key::Home => web::Step::First,
                    Key::End => web::Step::Last,
                    _ => return,
                };
                e.prevent_default();
                web::walk(".track-context-menu button", step);
            },
            div { class: "track-menu-title", "{song.title}" }
            for (label , icon , song , act) in items {
                button { key: "{label}", class: if label == "Play now" { "mobile-menu-play" }, role: "menuitem", disabled: label == "Download" && app.jobs.read().contains_key(&song.id),
                    onclick: move |_| run(&|app| act(app, &song)),
                    Icon { name: icon }
                    "{label}"
                }
            }
        }
    }
}

#[component]
pub fn MainMenu() -> Element {
    let mut app: App = use_context();
    let open = (app.popover)() == Some(Popover::Main);
    let item = move |label: &'static str, run: Callback<()>| {
        rsx! {
            button { class: "menu-item", role: "menuitem",
                onclick: move |_| {
                    app.close_menus();
                    run.call(());
                },
                span { "{label}" }
            }
        }
    };
    let music = use_callback(move |()| app.import(false, false));
    let folder = use_callback(move |()| app.import(true, *app.place.peek() == crate::Place::Books));
    let books = use_callback(move |()| app.import(false, true));
    let export = use_callback(move |()| app.dialog.set(Some(Dialog::Export)));
    let copy = use_callback(move |()| app.copy_library());
    let preferences = use_callback(move |()| app.go(crate::state::Place::Settings));
    let keys = use_callback(move |()| crate::computer::show_keys(app));
    let quit = use_callback(move |()| app.quit());
    rsx! {
        div { class: "popover-anchor", "data-menu": "1", onclick: |e| e.stop_propagation(),
            button { class: "btn flat icon", title: "Main menu", "aria-label": "Main menu", "aria-haspopup": "menu", "aria-expanded": "{open}", onclick: move |_| app.toggle_popover(Popover::Main), Icon { name: "list" } }
            if open {
                div { class: "popover menu main-menu", role: "menu", "aria-label": "Main menu",
                    {item("Import Music Files…", music)}
                    {item("Import Folder…", folder)}
                    {item("Import Audiobooks…", books)}
                    div { class: "menu-separator", role: "separator" }
                    {item("Export Library…", export)}
                    if !web::COMPUTER { {item("Save a Copy of the Library…", copy)} }
                    div { class: "menu-separator", role: "separator" }
                    {item("Preferences", preferences)}
                    if web::COMPUTER { {item("Keyboard Shortcuts", keys)} }
                    {item("Quit Timbre", quit)}
                }
            }
        }
    }
}

/// Dialogs that belong inside the window, over everything but the messages
#[component]
pub fn Sheets() -> Element {
    let app: App = use_context();
    rsx! {
        match (app.dialog)() {
            Some(Dialog::AddToPlaylist(song)) => rsx! { AddToPlaylist { song } },
            Some(Dialog::Export) => rsx! { Export {} },
            _ => rsx! {},
        }
        if let Some(text) = (app.toast)() {
            div { "data-menu": "1", class: "toast", role: "status", "{text}" }
        }
    }
}

#[component]
fn AddToPlaylist(song: SongRef) -> Element {
    let mut app: App = use_context();
    let asked = song.clone();
    rsx! {
        div { class: "dialog-backdrop", role: "dialog", "aria-modal": "true", "aria-label": "Add to playlist", onclick: move |_| app.dialog.set(None),
            div { class: "dialog", onclick: |e| e.stop_propagation(),
                h2 { class: "dialog-title", "Add to Playlist" }
                div { class: "boxed-list",
                    for list in app.playlists.read().iter().cloned() {
                        button { class: "row activatable", key: "{list.id}", onclick: { let (list, song) = (list.clone(), song.clone()); move |_| app.add_to_playlist(&list, &song) },
                            i { class: "bi bi-music-note-list row-icon" }
                            RowText { title: "{list.name}" }
                            span { class: "dim-label numeric", "{list.songs.len()}" }
                        }
                    }
                    button { class: "row activatable", onclick: move |_| app.dialog.set(Some(Dialog::NewPlaylist(Some(asked.clone())))),
                        i { class: "bi bi-plus-lg row-icon" }
                        RowText { title: "New Playlist…" }
                    }
                }
                div { class: "dialog-buttons", button { class: "btn", onclick: move |_| app.dialog.set(None), "Cancel" } }
            }
        }
    }
}

/// Something to choose for the export: an album or a book
#[derive(Clone, PartialEq)]
struct Item {
    id: String,
    title: String,
    note: String,
    meta: String,
    /// Their numbers in the library
    songs: Vec<String>,
    files: usize,
    seconds: u32,
    book: bool,
}

#[component]
fn Export() -> Element {
    let mut app: App = use_context();
    // `None` is everything
    let mut picked = use_signal(|| None::<HashSet<String>>);
    let mut format = use_signal(|| "Original");
    let library = (app.library)();
    let albums = library.albums.iter().map(|a| Item {
        id: format!("a:{}", a.id), title: a.title.clone(), note: dots(&[&a.artist, &a.year]), meta: count(a.songs.len(), "track"), songs: a.songs.iter().map(|s| s.id.clone()).collect(), files: a.songs.len(), seconds: a.songs.iter().map(|s| s.seconds).sum(), book: false,
    });
    let books = (app.books)();
    let books = books.iter().map(|b| Item {
        id: format!("b:{}", b.id), title: b.title.clone(),
        note: dots(&[&b.author, &if b.narrator.is_empty() { String::new() } else { format!("read by {}", b.narrator) }]),
        meta: count(b.chapters.len(), "chapter"), songs: b.chapters.iter().map(|c| c.id.clone()).collect(), files: b.chapters.len(), seconds: b.chapters.iter().map(|c| c.seconds).sum(), book: true,
    });
    let items: Vec<Item> = albums.chain(books).collect();
    let is_in = |item: &Item| picked.read().as_ref().is_none_or(|p| p.contains(&item.id));
    let chosen: Vec<&Item> = items.iter().filter(|i| is_in(i)).collect();
    let summary = summary(&chosen);
    let empty = chosen.is_empty();
    let ids: Vec<String> = chosen.iter().flat_map(|item| item.songs.clone()).collect();
    let every: HashSet<String> = items.iter().map(|i| i.id.clone()).collect();
    // Unticking while on Everything means all but this one
    let set = use_callback(move |(ids, on): (Vec<String>, bool)| {
        let mut now = picked.peek().clone().unwrap_or_else(|| every.clone());
        for id in ids {
            if on { now.insert(id) } else { now.remove(&id) };
        }
        picked.set(Some(now));
    });
    let note = if format() == "Original" {
        "Files are copied exactly as they sit on disk — no re-encoding, so lossless stays lossless.".to_string()
    } else {
        format!("Re-encoded to {format} before packing, which takes longer and is lossy.")
    };
    rsx! {
        div { "data-menu": "1", "data-sheet-wrap": "export", class: "dialog-backdrop", role: "dialog", "aria-modal": "true", "aria-label": "Export library",
            div { "data-sheet": "export", class: "dialog export-dialog",
                header { class: "headerbar dialog-header",
                    div { class: "headerbar-start", button { class: "btn", "data-touch": "1", onclick: move |_| app.dialog.set(None), "Cancel" } }
                    div { class: "headerbar-center", span { class: "headerbar-title", "Export Library" } }
                    div { class: "headerbar-end",
                        button { class: "btn suggested", disabled: empty, "data-touch": "1",
                            onclick: move |_| {
                                app.export(ids.clone(), format());
                            },
                            "Export…"
                        }
                    }
                }
                div { class: "dialog-content",
                    p { class: "dim-label body-text", "Saves your picks as one .zip file. Large exports take a while." }
                    div { class: "boxed-list",
                        div { class: "row",
                            RowText { title: "Include" }
                            Choices { label: "Include", options: vec![("Everything", true), ("Choose items", false)], chosen: picked.read().is_none(),
                                on_choose: move |all| {
                                    if all {
                                        picked.set(None);
                                    } else if picked.peek().is_none() {
                                        picked.set(Some(HashSet::new()));
                                    }
                                }
                            }
                        }
                        div { class: "row",
                            RowText { title: "Audio" }
                            Choices { label: "Audio format", options: ["Original", "MP3 320", "Opus 128"].map(|f| (f, f)).to_vec(), chosen: format(), on_choose: move |f| format.set(f) }
                        }
                    }
                    p { class: "dim-label group-description", "{note}" }
                    for (title , book) in [("Music", false), ("Audiobooks", true)] {
                        if items.iter().any(|i| i.book == book) {
                            ExportGroup { key: "{title}", title, items: items.iter().filter(|i| i.book == book).map(|i| (i.clone(), is_in(i))).collect(), on_set: set }
                        }
                    }
                    p { class: "dim-label export-summary", "{summary}" }
                }
            }
        }
    }
}

fn summary(chosen: &[&Item]) -> String {
    if chosen.is_empty() {
        return "Nothing chosen yet".into();
    }
    let books = chosen.iter().filter(|i| i.book).count();
    let albums = chosen.len() - books;
    let or_none = |n: usize, word: &str| if n > 0 { count(n, word) } else { String::new() };
    let files: usize = chosen.iter().map(|i| i.files).sum();
    let seconds: u32 = chosen.iter().map(|i| i.seconds).sum();
    let minutes = (seconds % 3600 + 30) / 60;
    let time = if seconds >= 3600 { format!("{}h {minutes}m", seconds / 3600) } else { format!("{minutes}m") };
    dots(&[&or_none(albums, "album"), &or_none(books, "audiobook"), &format!("{files} files"), &time])
}

#[component]
fn ExportGroup(title: &'static str, items: Vec<(Item, bool)>, on_set: Callback<(Vec<String>, bool)>) -> Element {
    let ids: Vec<String> = items.iter().map(|(i, _)| i.id.clone()).collect();
    let none = ids.clone();
    rsx! {
        div { class: "group-header",
            h3 { class: "group-title", "{title}" }
            div { class: "button-row",
                button { class: "btn flat small", onclick: move |_| on_set.call((ids.clone(), true)), "All" }
                button { class: "btn flat small", onclick: move |_| on_set.call((none.clone(), false)), "None" }
            }
        }
        div { class: "boxed-list",
            for (item , on) in items {
                button { class: "row activatable", key: "{item.id}", role: "checkbox", "aria-checked": "{on}", onclick: { let id = item.id.clone(); move |_| on_set.call((vec![id.clone()], !on)) },
                    span { class: "check", Icon { name: "check-lg" } }
                    RowText { title: "{item.title}", note: "{item.note}" }
                    span { class: "dim-label numeric", "{item.meta}" }
                }
            }
        }
    }
}

/// Dialogs with a form
#[component]
pub fn Questions() -> Element {
    let app: App = use_context();
    match (app.dialog)() {
        Some(Dialog::NewPlaylist(song)) => rsx! { NewPlaylist { song } },
        Some(Dialog::DeletePlaylist(list)) => rsx! {
            Question { title: "Delete Playlist?", action: "Delete", danger: true, on_yes: { let id = list.id.clone(); move |()| app.delete_playlist(&id) },
                p { "“{list.name}” will be removed. The songs stay in your library and no files are deleted." }
            }
        },
        Some(Dialog::DeleteDownload(song)) => rsx! {
            Question { title: "Delete download?", action: "Delete Download", danger: true, on_yes: { let song = song.clone(); move |()| app.delete_download(&song) },
                p { "Delete “{song.title}” from this device? This removes the downloaded file and its library, playlist and queue entries. You can download it again later." }
            }
        },
        Some(Dialog::LastFm) => rsx! { ConnectLastFm {} },
        Some(dialog) if web::COMPUTER => rsx! { crate::care::CareDialog { dialog } },
        _ => rsx! {},
    }
}

#[component]
fn ConnectLastFm() -> Element {
    let app: App = use_context();
    let (mut key, mut secret) = (use_signal(String::new), use_signal(String::new));
    rsx! {
        Question { title: "Connect Last.fm", action: "Connect", on_yes: move |()| app.connect_lastfm(key.peek().clone(), secret.peek().clone()),
            p { "Enter your Last.fm API details, then approve in your browser." }
            label { "API key" input { name: "key", required: true, autocomplete: "off", value: "{key}", oninput: move |e| key.set(e.value()) } }
            label { "Shared secret" input { name: "secret", r#type: "password", required: true, autocomplete: "off", value: "{secret}", oninput: move |e| secret.set(e.value()) } }
        }
    }
}

#[component]
fn NewPlaylist(song: Option<SongRef>) -> Element {
    let app: App = use_context();
    let mut name = use_signal(String::new);
    rsx! {
        Question { title: "New playlist", action: "Create", on_yes: move |()| app.create_playlist(&name.peek(), song.clone()),
            label { "Name"
                input { name: "name", required: true, maxlength: "100", placeholder: "My playlist", value: "{name}", oninput: move |e| name.set(e.value()), onmounted: move |e| async move { let _ = e.set_focus(true).await; } }
            }
        }
    }
}

#[component]
fn Question(title: &'static str, action: &'static str, #[props(default)] danger: bool, on_yes: EventHandler<()>, children: Element) -> Element {
    let mut app: App = use_context();
    rsx! {
        div { class: "timbre-dialog", role: "dialog", "aria-modal": "true", "aria-label": title, onclick: move |_| app.dialog.set(None),
            form { onclick: |e| e.stop_propagation(),
                onsubmit: move |e| {
                    e.prevent_default();
                    on_yes.call(());
                },
                h2 { "{title}" }
                {children}
                div { class: "actions",
                    // Enter must not delete by accident
                    button { r#type: "button", onclick: move |_| app.dialog.set(None), onmounted: move |e| async move { if danger { let _ = e.set_focus(true).await; } }, "Cancel" }
                    button { r#type: "submit", class: if danger { "danger" } else { "" }, "{action}" }
                }
            }
        }
    }
}
