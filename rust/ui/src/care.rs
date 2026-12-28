//! Looking after the files of a library on a computer: folders that are checked, duplicates, damage, repairs,
//! tags, and music from other places than YouTube Music

use crate::data::{self, ask, file_of, SongRef};
use crate::parts::*;
use crate::settings::RowText;
use crate::state::{App, Dialog};
use crate::web;
use dioxus::core::spawn_forever;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{HashMap, HashSet};

/// A folder whose changes come into the library
#[derive(Clone, PartialEq, Deserialize)]
pub struct Folder {
    pub path: String,
    pub book: bool,
}

/// The connection to Discord
#[derive(Clone, Default, PartialEq, Deserialize)]
pub struct Discord {
    pub on: bool,
    /// Whether there is an application ID from before
    pub known: bool,
    pub connected: bool,
    pub status: String,
}

#[derive(Clone, Default, PartialEq, Deserialize)]
pub struct Update {
    pub message: String,
    /// There is nothing to check for right now
    pub busy: bool,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Problem {
    id: String,
    problem: String,
}

/// What only a computer has, beside the rest of `App`
#[derive(Clone, Copy)]
pub struct Care {
    /// What to say about the long work that is under way
    pub task: Signal<Option<String>>,
    pub folders: Signal<Vec<Folder>>,
    /// The songs whose files were gone at the last look
    pub missing: Signal<Vec<String>>,
    pub discord: Signal<Discord>,
    pub hide_books: Signal<bool>,
    pub update: Signal<Update>,
    /// Where to search
    pub source: Signal<Source>,
}

impl Care {
    pub fn new(hide_books: bool) -> Self {
        Care { task: Signal::default(), folders: Signal::default(), missing: Signal::default(), discord: Signal::default(), hide_books: Signal::new(hide_books), update: Signal::default(), source: Signal::default() }
    }
}

/// A long job. Its result is `None` if it was cancelled.
fn job<T: serde::de::DeserializeOwned + 'static>(app: App, name: &'static str, about: impl Serialize + 'static, done: impl FnOnce(T) + 'static) {
    spawn_forever(async move {
        let answer = ask::<Option<T>>(name, about).await;
        app.look();
        match answer {
            Ok(Some(result)) => done(result),
            Ok(None) => {}
            Err(error) => app.say(error),
        }
    });
}

#[derive(Deserialize)]
struct Checked {
    added: usize,
    updated: usize,
    moved: usize,
    missing: Vec<String>,
    /// Folders that could not be read
    unavailable: usize,
}

/// What to say about a check, if anything. `quiet`: nobody asked for it.
fn told(checked: &Checked, quiet: bool) -> Option<String> {
    let parts: Vec<String> = [(checked.added, "added"), (checked.updated, "updated"), (checked.moved, "moved"), (checked.missing.len(), "missing")].iter().filter(|(n, _)| *n > 0).map(|(n, what)| format!("{n} {what}")).collect();
    if !parts.is_empty() && (!quiet || checked.added + checked.updated > 0) {
        return Some(format!("Music folders: {}", parts.join(", ")));
    }
    (!quiet && parts.is_empty()).then(|| if checked.unavailable > 0 { "A music folder is missing. Is its drive connected?" } else { "Library up to date" }.into())
}

#[derive(Deserialize)]
struct Saved {
    saved: usize,
    failed: usize,
}

impl App {
    /// Once, at the start
    pub fn start_care(self) {
        self.refresh_folders();
        if !self.care.folders.peek().is_empty() {
            self.check_folders(true);
        }
    }

    pub fn refresh_folders(mut self) {
        if let Some(folders) = web::tell("folders", "null").ok().and_then(|text| serde_json::from_str(&text).ok()) {
            self.care.folders.set(folders);
        }
    }

    pub fn check_folders(mut self, quiet: bool) {
        job(self, "checkFolders", quiet, move |checked: Checked| {
            if let Some(text) = told(&checked, quiet) {
                self.say(text);
            }
            self.care.missing.set(checked.missing);
        });
    }

    fn remove_folder(self, path: &str) {
        match data::tell("removeFolder", path) {
            Ok(()) => self.say("Folder removed. Its songs stay in your library."),
            Err(error) => self.say(error),
        }
        self.refresh_folders();
    }

    fn find_duplicates(mut self) {
        #[derive(Deserialize)]
        struct Found {
            groups: Vec<Vec<String>>,
            failed: usize,
        }
        job(self, "duplicates", (), move |found: Found| self.dialog.set(Some(Dialog::Duplicates { groups: found.groups, failed: found.failed })));
    }

    fn check_files(mut self) {
        #[derive(Deserialize)]
        struct Found {
            checked: usize,
            problems: Vec<Problem>,
        }
        job(self, "checkFiles", (), move |found: Found| self.dialog.set(Some(Dialog::Problems { checked: found.checked, problems: found.problems })));
    }

    fn repair(self, song: &SongRef, kind: &'static str, format: &'static str) {
        job(self, "repair", json!({ "id": song.id, "kind": kind, "format": format }), move |title: String| self.say(format!("Saved “{title}” beside the original")));
    }

    fn save_from_source(self, source: Source, id: &str, names: Vec<String>) {
        job(self, "sourceSave", json!({ "provider": source.id(), "id": id, "names": names }), move |saved: Saved| {
            let failed = if saved.failed > 0 { format!(". {} could not be downloaded.", saved.failed) } else { String::new() };
            self.say(format!("Saved {} to your library{failed}", count(saved.saved, "song")));
        });
    }

    pub fn cancel_task(self) {
        let _ = data::tell("cancelTask", ());
    }

    pub fn toggle_discord(mut self) {
        let now = self.care.discord.peek().clone();
        let done = if now.on {
            data::tell("discordDisconnect", ())
        } else if now.known {
            data::tell("discordConnect", "")
        } else {
            return self.dialog.set(Some(Dialog::Discord));
        };
        if let Err(error) = done {
            self.say(error);
        }
        self.look();
    }

    fn connect_discord(mut self, id: &str) {
        match data::tell("discordConnect", id) {
            Ok(()) => self.dialog.set(None),
            Err(error) => self.say(error),
        }
        self.look();
    }
}

fn is_lossless(song: &SongRef) -> bool {
    ["FLAC", "WAV"].contains(&song.format.as_str())
}

/// Best copy first: lossless, then the higher bitrate, then the one added earlier
fn by_quality(songs: &mut [SongRef]) {
    songs.sort_by_key(|song| std::cmp::Reverse((is_lossless(song), song.bitrate, song.days_since_added)));
}

fn size(bytes: u64) -> String {
    if bytes >= 1 << 30 { format!("{:.1} GB", bytes as f64 / (1u64 << 30) as f64) } else { megabytes(bytes) }
}

fn describe(song: &SongRef) -> String {
    let rate = if song.bitrate > 0 && !is_lossless(song) { format!(" {} kbps", (song.bitrate + 500) / 1000) } else { String::new() };
    dots(&[&song.artist, if song.album == "Singles" { "" } else { &song.album }, format!("{}{rate}", song.format).trim(), &size(song.bytes)])
}

// The settings

#[component]
pub fn FoldersGroup() -> Element {
    let mut app: App = use_context();
    let folders = (app.care.folders)();
    let missing = app.care.missing.read().len();
    let note = if folders.is_empty() { "Add a folder to keep your library in sync." } else { "Finds new, edited and moved files. Also runs at startup." };
    rsx! {
        div { class: "pref-group",
            h2 { id: "settings-folders", tabindex: "-1", class: "group-title", "Music Folders" }
            div { class: "boxed-list",
                for folder in folders {
                    div { class: "row", key: "{folder.path}{folder.book}",
                        i { class: if folder.book { "bi bi-headphones row-icon" } else { "bi bi-folder row-icon" } }
                        RowText { title: folder.path.rsplit('/').next().filter(|name| !name.is_empty()).unwrap_or(&folder.path), note: if folder.book { format!("{} · audiobooks", folder.path) } else { folder.path.clone() } }
                        button { class: "btn flat icon small", title: "Stop checking this folder", "aria-label": "Stop checking {folder.path}", onclick: move |_| app.remove_folder(&folder.path), Icon { name: "x-lg" } }
                    }
                }
                div { class: "row",
                    RowText { title: "Check for Changes", note }
                    button { class: "btn", onclick: move |_| app.import(true, false), "Add Folder…" }
                    button { class: "btn", disabled: app.care.task.read().is_some(), onclick: move |_| app.check_folders(false), "Check Now" }
                }
                if missing > 0 {
                    div { class: "row",
                        i { class: "bi bi-exclamation-triangle row-icon" }
                        RowText { title: count(missing, "Missing Song"), note: "Files deleted or moved" }
                        button { class: "btn", onclick: move |_| app.dialog.set(Some(Dialog::Missing)), "Review…" }
                    }
                }
            }
        }
    }
}

#[component]
pub fn LibraryGroup() -> Element {
    let mut app: App = use_context();
    let busy = app.care.task.read().is_some();
    rsx! {
        div { class: "pref-group",
            h2 { id: "settings-library", tabindex: "-1", class: "group-title", "Library" }
            div { class: "boxed-list",
                div { class: "row",
                    RowText { title: "Duplicate Songs", note: "Finds copies by sound, even with other names or formats" }
                    button { class: "btn", disabled: busy, onclick: move |_| app.find_duplicates(), "Find Duplicates" }
                }
                div { class: "row",
                    RowText { title: "Damaged Files", note: "Finds broken or incomplete files" }
                    button { class: "btn", disabled: busy, onclick: move |_| app.check_files(), "Check Files" }
                }
                div { class: "row",
                    RowText { title: "Statistics", note: "Sizes, formats and top plays" }
                    button { class: "btn", onclick: move |_| app.dialog.set(Some(Dialog::Statistics)), "Show" }
                }
            }
        }
    }
}

#[component]
pub fn DiscordGroup() -> Element {
    let mut app: App = use_context();
    let discord = (app.care.discord)();
    let hide = (app.care.hide_books)();
    let shared = match app.queue.read().current() {
        _ if !discord.connected => "Nothing is shared".to_string(),
        Some(song) if song.book && hide => "Listening to an audiobook".into(),
        Some(song) if (app.playing)() => format!("Listening to {} — {}", song.title, song.artist),
        _ => "Timbre is paused".into(),
    };
    rsx! {
        div { class: "pref-group",
            h2 { id: "settings-discord", tabindex: "-1", class: "group-title", "Discord" }
            div { class: "boxed-list",
                div { class: "row",
                    RowText { title: "Rich Presence", note: discord.status }
                    Switch { label: "Discord rich presence", on: discord.on, on_toggle: move |()| app.toggle_discord() }
                }
                div { class: "row",
                    RowText { title: "Keep Audiobooks Private", note: "Hides book titles" }
                    Switch { label: "Keep audiobooks private", on: hide, on_toggle: move |()| app.care.hide_books.set(!hide) }
                }
                div { class: "row",
                    span { class: "row-text",
                        span { class: "row-subtitle", "Shared now" }
                        span { class: "row-title mono", "{shared}" }
                    }
                }
                if discord.known {
                    div { class: "row",
                        RowText { title: "Discord Application", note: "Used for rich presence" }
                        button { class: "btn", onclick: move |_| app.dialog.set(Some(Dialog::Discord)), "Change…" }
                    }
                }
            }
        }
    }
}

// The dialogs

#[component]
pub fn CareDialog(dialog: Dialog) -> Element {
    match dialog {
        Dialog::Duplicates { groups, failed } => rsx! { Duplicates { groups, failed } },
        Dialog::Problems { checked, problems } => rsx! { Problems { checked, problems } },
        Dialog::Missing => rsx! { Missing {} },
        Dialog::Statistics => rsx! { Statistics {} },
        Dialog::Repair(song) => rsx! { Repair { song } },
        Dialog::Tags(song) => rsx! { EditTags { key: "{song.id}", song } },
        Dialog::Discord => rsx! { ConnectDiscord {} },
        _ => rsx! {},
    }
}

#[component]
fn Window(title: &'static str, #[props(default)] wide: bool, #[props(default)] actions: Option<Element>, children: Element) -> Element {
    let mut app: App = use_context();
    rsx! {
        div { class: "timbre-dialog care-dialog", role: "dialog", "aria-modal": "true", "aria-label": title, onclick: move |_| app.dialog.set(None),
            form { class: if wide { "wide" } else { "" }, onclick: |e| e.stop_propagation(), onsubmit: |e| e.prevent_default(),
                h2 { "{title}" }
                div { class: "care-body", {children} }
                div { class: "actions",
                    if let Some(actions) = actions { {actions} } else { CloseButton { name: "Close" } }
                }
            }
        }
    }
}

#[component]
fn CloseButton(name: &'static str) -> Element {
    let mut app: App = use_context();
    rsx! { button { r#type: "button", onclick: move |_| app.dialog.set(None), onmounted: move |e| async move { let _ = e.set_focus(true).await; }, "{name}" } }
}

fn by_id(app: App) -> HashMap<String, SongRef> {
    app.songs.read().iter().map(|song| (song.id.clone(), song.clone())).collect()
}

#[component]
fn SongText(song: SongRef, note: String, #[props(default)] best: bool) -> Element {
    let file = file_of(&song);
    rsx! {
        span { class: "care-text",
            strong {
                "{song.title}"
                if best { em { "Best copy" } }
            }
            small { "{note}" }
            small { title: "{file}", "{file}" }
        }
    }
}

/// Takes songs out of the library. With `instead`, playlists and favourites get that song.
async fn remove(mut app: App, ids: Vec<String>, instead: Option<String>, trash: bool) -> bool {
    let done = ask::<Option<()>>("removeSongs", json!({ "ids": ids, "instead": instead, "trash": trash })).await;
    if done.is_ok() {
        app.care.missing.write().retain(|id| !ids.contains(id));
    }
    app.look();
    done.map_err(|error| app.say(error)).is_ok()
}

#[component]
fn Duplicates(groups: Vec<Vec<String>>, failed: usize) -> Element {
    let app: App = use_context();
    let mut busy = use_signal(|| false);
    let songs = by_id(app);
    let none = if groups.is_empty() { "No duplicates found." } else { "No duplicates left." };
    let groups: Vec<Vec<SongRef>> = groups.iter().map(|ids| {
        let mut group: Vec<SongRef> = ids.iter().filter_map(|id| songs.get(id).cloned()).collect();
        by_quality(&mut group);
        group
    }).filter(|group| group.len() > 1).collect();
    let drop = move |id: &str, keep: Option<String>, trash: bool| {
        let id = id.to_string();
        busy.set(true);
        spawn_forever(async move {
            if remove(app, vec![id], keep, trash).await {
                app.say(if trash { "Moved to the trash" } else { "Removed. The file is still on your disk." });
            }
            // The dialog may be gone by now
            if let Ok(mut busy) = busy.try_write() {
                *busy = false;
            }
        });
    };
    rsx! {
        Window { title: "Duplicate Songs", wide: true,
            p { if groups.is_empty() { "{none}" } else { "Best copy first. Playlists switch to the copy you keep." } }
            for group in groups {
                section { class: "care-list", key: "{group[0].id}", "aria-label": "{group[0].title}",
                    for (at , song) in group.iter().cloned().enumerate() {
                        div { class: "care-row", key: "{song.id}",
                            SongText { note: describe(&song), best: at == 0, song: song.clone() }
                            for (name , hint , trash) in [("Remove", "Keeps the file on your disk", false), ("Trash", "Moves the file to the trash", true)] {
                                button { r#type: "button", key: "{name}", disabled: busy(), title: hint,
                                    onclick: {
                                        let (id, keep) = (song.id.clone(), group.iter().find(|other| other.id != song.id).map(|keep| keep.id.clone()));
                                        let mut drop = drop;
                                        move |_| drop(&id, keep.clone(), trash)
                                    },
                                    "{name}"
                                }
                            }
                        }
                    }
                }
            }
            if failed > 0 {
                p { "{count(failed, \"file\")} could not be read. Use Check Files to see why." }
            }
        }
    }
}

#[component]
fn Problems(checked: usize, problems: Vec<Problem>) -> Element {
    let app: App = use_context();
    let songs = by_id(app);
    let text = if problems.is_empty() {
        format!("{} checked. No problems found.", count(checked, "file"))
    } else {
        format!("{} in {}. Timbre did not change anything. Replace these files from a backup or download them again.", count(problems.len(), "problem"), count(checked, "file"))
    };
    let rows: Vec<(SongRef, String)> = problems.into_iter().filter_map(|problem| Some((songs.get(&problem.id)?.clone(), problem.problem))).collect();
    rsx! {
        Window { title: "File Check", wide: !rows.is_empty(),
            p { "{text}" }
            if !rows.is_empty() {
                section { class: "care-list",
                    for (song , problem) in rows {
                        div { class: "care-row", key: "{song.id}",
                            span { class: "care-text",
                                strong { if song.book { "{song.album}" } else { "{song.title}" } }
                                small { "{problem}" }
                                small { title: file_of(&song), {file_of(&song)} }
                            }
                            button { r#type: "button",
                                onclick: move |_| {
                                    if let Err(error) = data::tell("showFile", &song.id) {
                                        app.say(error);
                                    }
                                },
                                "Show File"
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn Missing() -> Element {
    let mut app: App = use_context();
    let ids: HashSet<String> = app.care.missing.read().iter().cloned().collect();
    let songs: Vec<SongRef> = app.songs.read().iter().filter(|song| ids.contains(&song.id)).cloned().collect();
    let actions = rsx! {
        CloseButton { name: "Keep Them" }
        button { r#type: "button", class: "danger",
            onclick: move |_| {
                let ids = ids.iter().cloned().collect();
                spawn_forever(async move {
                    if remove(app, ids, None, false).await {
                        app.dialog.set(None);
                    }
                });
            },
            "Remove from Library"
        }
    };
    rsx! {
        Window { title: "Missing Songs", wide: true, actions,
            p { "These files are missing. If their drive is unplugged, connect it and check again. Removing them also removes them from playlists." }
            section { class: "care-list",
                for song in songs {
                    div { class: "care-row", key: "{song.id}", SongText { note: "{song.artist}", song } }
                }
            }
        }
    }
}

fn thousands(n: usize) -> String {
    let text = n.to_string();
    let first = text.len() % 3;
    text.char_indices().flat_map(|(at, digit)| (at > 0 && at % 3 == first).then_some(',').into_iter().chain([digit])).collect()
}

fn how_long(seconds: u64) -> String {
    match seconds {
        172_800.. => format!("{:.1} days", seconds as f64 / 86_400.0),
        3600.. => format!("{:.1} hours", seconds as f64 / 3600.0),
        _ => count((seconds as usize + 30) / 60, "minute"),
    }
}

#[component]
fn Statistics() -> Element {
    let app: App = use_context();
    let songs = app.songs.read();
    let music: Vec<&SongRef> = songs.iter().filter(|song| !song.book).collect();
    let bytes: u64 = music.iter().map(|song| song.bytes).sum();
    let unknown = |text: &str, none: &str| text.is_empty() || text == none;
    let mut formats: Vec<(String, usize, u64)> = Vec::new();
    for song in &music {
        let name = if song.online { "Online" } else { song.format_name() };
        match formats.iter_mut().find(|(known, ..)| known == name) {
            Some((_, n, bytes)) => (*n, *bytes) = (*n + 1, *bytes + song.bytes),
            None => formats.push((name.into(), 1, song.bytes)),
        }
    }
    formats.sort_by_key(|(_, n, _)| std::cmp::Reverse(*n));
    let books = app.books.read().len();
    let mut library = vec![
        ("Songs".to_string(), thousands(music.len())),
        ("Albums".into(), thousands(app.library.read().albums.iter().filter(|album| album.title != "Singles").count())),
        ("Artists".into(), thousands(music.iter().map(|song| &song.artist).collect::<HashSet<_>>().len())),
    ];
    if books > 0 {
        library.push(("Audiobooks".into(), thousands(books)));
    }
    library.extend([
        ("Playing time".into(), how_long(music.iter().map(|song| u64::from(song.seconds)).sum())),
        ("Size on disk".into(), size(bytes)),
        ("Without an artist or album".into(), thousands(music.iter().filter(|song| !song.online && (unknown(&song.artist, "Unknown artist") || unknown(&song.album, "Singles"))).count())),
    ]);
    let formats = formats.into_iter().map(|(name, n, bytes)| (name, dots(&[&count(n, "song"), &if bytes > 0 { size(bytes) } else { String::new() }]))).collect();
    let mut known: HashMap<&str, &SongRef> = HashMap::new();
    let (favourites, playlists, queue) = (app.favourites.read(), app.playlists.read(), app.queue.read());
    for song in songs.iter().chain(favourites.iter()).chain(playlists.iter().flat_map(|list| &list.songs)).chain(&queue.songs) {
        known.entry(&song.id).or_insert(song);
    }
    let plays = app.plays.read();
    let mut top: Vec<(&SongRef, u32)> = plays.iter().filter_map(|(id, n)| Some((*known.get(id.as_str())?, *n))).filter(|(song, n)| !song.book && *n > 0).collect();
    top.sort_by(|(one, few), (other, many)| many.cmp(few).then_with(|| one.title.cmp(&other.title)));
    let mut artists: Vec<(String, u32)> = top.iter().fold(HashMap::<String, u32>::new(), |mut all, (song, n)| {
        *all.entry(song.artist.clone()).or_default() += n;
        all
    }).into_iter().collect();
    artists.sort_by(|(one, few), (other, many)| many.cmp(few).then_with(|| one.cmp(other)));
    let top = top.into_iter().take(10).map(|(song, n)| (format!("{} · {}", song.title, song.artist), count(n as usize, "play"))).collect();
    let artists = artists.into_iter().take(5).map(|(name, n)| (name, count(n as usize, "play"))).collect();
    rsx! {
        Window { title: "Library Statistics", wide: true,
            Table { title: "Library", rows: library }
            Table { title: "Formats", rows: formats }
            Table { title: "Most Played Songs", rows: top }
            Table { title: "Most Played Artists", rows: artists }
        }
    }
}

#[component]
fn Table(title: &'static str, rows: Vec<(String, String)>) -> Element {
    rsx! {
        if !rows.is_empty() {
            section {
                h3 { "{title}" }
                dl { class: "care-list",
                    for (at , (name , value)) in rows.into_iter().enumerate() {
                        div { class: "care-row", key: "{at}", dt { "{name}" } dd { "{value}" } }
                    }
                }
            }
        }
    }
}

const REPAIRS: [(&str, &str, &str); 5] = [
    ("denoise", "Light hiss", "Removes clicks and light hiss. Try this first."),
    ("declick", "Clicks and crackle", "Fixes clicks, pops and clipping only."),
    ("vinyl", "Vinyl or tape", "Removes clicks, surface noise and rumble."),
    ("strong", "Heavy hiss", "For very noisy recordings. Can sound watery, so compare it with the original."),
    ("enhance", "Dull, low-quality file", "Adds imitation treble. It cannot restore the original sound."),
];

#[component]
fn Repair(song: SongRef) -> Element {
    let mut app: App = use_context();
    let (mut kind, mut format) = (use_signal(|| "denoise"), use_signal(|| "FLAC"));
    let title = song.title.clone();
    let actions = rsx! {
        button { r#type: "button", onclick: move |_| app.dialog.set(None), "Cancel" }
        button { r#type: "button", class: "primary", disabled: app.care.task.read().is_some(),
            onclick: move |_| {
                app.dialog.set(None);
                app.repair(&song, *kind.peek(), *format.peek());
            },
            "Make Repaired Copy"
        }
    };
    rsx! {
        Window { title: "Repair Audio", actions,
            p { "Saves a new copy of “{title}” beside the original. The original is not changed." }
            div { class: "tag-matches care-options", role: "radiogroup", "aria-label": "Repair",
                for (id , name , text) in REPAIRS {
                    button { r#type: "button", role: "radio", "aria-checked": "{kind() == id}", key: "{id}", onclick: move |_| kind.set(id),
                        span { strong { "{name}" } small { "{text}" } }
                    }
                }
            }
            div { class: "care-format",
                span { "Format" }
                div { class: "toggle-group", role: "group", "aria-label": "Format",
                    for name in ["FLAC", "MP3 320"] {
                        button { r#type: "button", key: "{name}", "aria-pressed": "{format() == name}", onclick: move |_| format.set(name), "{name}" }
                    }
                }
            }
        }
    }
}

#[component]
fn ConnectDiscord() -> Element {
    let mut app: App = use_context();
    let mut id = use_signal(String::new);
    let title = if app.care.discord.peek().known { "Change Discord Application" } else { "Connect Discord" };
    rsx! {
        div { class: "timbre-dialog", role: "dialog", "aria-modal": "true", "aria-label": title, onclick: move |_| app.dialog.set(None),
            form { onclick: |e| e.stop_propagation(),
                onsubmit: move |e| {
                    e.prevent_default();
                    app.connect_discord(&id.peek());
                },
                h2 { "{title}" }
                p { "Open Discord, then enter your application ID." }
                label { "Application ID" input { name: "id", required: true, pattern: "[0-9]{{16,22}}", inputmode: "numeric", value: "{id}", oninput: move |e| id.set(e.value()) } }
                div { class: "actions",
                    button { r#type: "button", onclick: move |_| app.dialog.set(None), "Cancel" }
                    button { r#type: "submit", "Connect" }
                }
            }
        }
    }
}

// Tags

/// A song that Deezer or MusicBrainz knows
#[derive(Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Match {
    provider: String,
    id: String,
    title: String,
    artist: String,
    album: String,
    duration: f64,
    year: u32,
    track_number: u32,
    album_artist: String,
    disc_number: u32,
    isrc: String,
}

/// The five fields, in the order of the dialog
type Fields = [String; 5];

fn number(n: u32) -> String {
    if n > 0 { n.to_string() } else { String::new() }
}

fn fields_of(song: &SongRef) -> Fields {
    let known = |text: &str, none: &str| if text == none { String::new() } else { text.to_string() };
    [song.title.clone(), known(&song.artist, "Unknown artist"), known(&song.album, "Singles"), song.year.clone(), number(song.track)]
}

/// Details that the match doesn't know stay as they were
fn take_over(fields: &Fields, found: &Match) -> Fields {
    let new = [found.title.clone(), found.artist.clone(), if found.album == "Singles" { String::new() } else { found.album.clone() }, number(found.year), number(found.track_number)];
    std::array::from_fn(|at| if new[at].is_empty() { fields[at].clone() } else { new[at].clone() })
}

/// The fields without what the match before gave them. What the user typed since then stays.
fn without(fields: &Fields, given: &Option<(Fields, Fields)>) -> Fields {
    let Some((before, after)) = given else { return fields.clone() };
    std::array::from_fn(|at| if fields[at] == after[at] { before[at].clone() } else { fields[at].clone() })
}

#[component]
fn EditTags(song: SongRef) -> Element {
    let mut app: App = use_context();
    let mut fields = use_signal(|| fields_of(&song));
    // The fields before and after the last match
    let mut given = use_signal(|| None::<(Fields, Fields)>);
    // What a match knows beside the fields
    let mut extra = use_signal(Match::default);
    let mut query = use_signal(String::new);
    let mut matches = use_signal(|| None::<Vec<Match>>);
    let mut picked = use_signal(String::new);
    let mut busy = use_signal(|| "");
    let mut error = use_signal(String::new);
    let id = song.id.clone();
    let search = use_callback(move |()| {
        if !busy.peek().is_empty() {
            return;
        }
        busy.set("search");
        error.set(String::new());
        let id = id.clone();
        spawn(async move {
            match ask("tagSearch", json!({ "id": id, "query": *query.peek() })).await {
                Ok(found) => {
                    matches.set(Some(found));
                    picked.set(String::new());
                }
                Err(why) => error.set(why),
            }
            busy.set("");
        });
    });
    let pick = use_callback(move |found: Match| {
        if !busy.peek().is_empty() {
            return;
        }
        busy.set("details");
        error.set(String::new());
        picked.set(found.provider.clone() + &found.id);
        spawn(async move {
            let mut full = found.clone();
            if found.provider == "deezer" {
                match ask("tagDetails", found.id).await {
                    Ok(more) => full = more,
                    Err(why) => error.set(format!("{why} The year and track number are missing.")),
                }
            }
            let before = without(&fields.peek(), &given.peek());
            let new = take_over(&before, &full);
            fields.set(new.clone());
            given.set(Some((before, new)));
            extra.set(full);
            busy.set("");
        });
    });
    let id = song.id.clone();
    let save = move |e: FormEvent| {
        e.prevent_default();
        if !busy.peek().is_empty() {
            return;
        }
        busy.set("save");
        error.set(String::new());
        let ([title, artist, album, year, track], more) = (fields.peek().clone(), extra.peek().clone());
        let tags = json!({ "title": title, "artist": artist, "album": album, "year": year, "trackNumber": track, "albumArtist": more.album_artist, "discNumber": more.disc_number, "isrc": more.isrc });
        let id = id.clone();
        spawn(async move {
            match ask::<String>("tagWrite", json!({ "id": id, "tags": tags })).await {
                Ok(_) => {
                    app.look();
                    app.say("Tags saved");
                    app.dialog.set(None);
                }
                Err(why) => {
                    error.set(why);
                    busy.set("");
                }
            }
        });
    };
    let input = move |at: usize, label: &'static str, about: [Option<&'static str>; 4]| {
        let [most, mode, pattern, title] = about;
        rsx! {
            label { "{label}"
                input { value: "{fields.read()[at]}", oninput: move |e| fields.write()[at] = e.value(), autocomplete: "off", required: at == 0, maxlength: most, inputmode: mode, pattern, title }
            }
        }
    };
    let long = [Some("500"), None, None, None];
    let working = !busy.read().is_empty();
    let some = matches.read().as_ref().is_some_and(|found| !found.is_empty());
    rsx! {
        div { class: "timbre-dialog tag-dialog", role: "dialog", "aria-modal": "true", "aria-label": "Edit Tags", onclick: move |_| app.dialog.set(None),
            form { onclick: |e| e.stop_propagation(), onsubmit: save,
                h2 { "Edit Tags" }
                div { class: "tag-search",
                    input { "aria-label": "Look up song", placeholder: "Song and artist, or leave empty", value: "{query}", maxlength: "200", oninput: move |e| query.set(e.value()),
                        onkeydown: move |e| {
                            if e.key() == Key::Enter {
                                e.prevent_default();
                                search.call(());
                            }
                        }
                    }
                    button { r#type: "button", class: "btn", disabled: working, onclick: move |_| search.call(()), if busy() == "search" { "Finding…" } else { "Find Matches" } }
                }
                if some {
                    div { class: "tag-matches", role: "radiogroup", "aria-label": "Matches",
                        for found in matches.read().iter().flatten().cloned() {
                            button { r#type: "button", role: "radio", "aria-checked": if picked() == found.provider.clone() + &found.id { "true" } else { "false" }, disabled: working, key: "{found.provider}{found.id}",
                                onclick: { let found = found.clone(); move |_| pick.call(found.clone()) },
                                span {
                                    strong { "{found.title}" }
                                    small { {dots(&[&found.artist, &found.album, &number(found.year)])} }
                                }
                                span { class: "tag-length", if found.duration > 0.0 { {time(found.duration.round() as u32)} } else { "—" } }
                            }
                        }
                    }
                } else if matches.read().is_some() {
                    p { role: "status", "No matches. Try song and artist." }
                }
                if some && song.seconds > 0 {
                    p { class: "tag-hint", "This file is {time(song.seconds)} long. A match of the same length is usually the right one." }
                }
                {input(0, "Title", long)}
                {input(1, "Artist", long)}
                {input(2, "Album", long)}
                div { class: "tag-pair",
                    {input(3, "Year", [None, Some("numeric"), Some("[0-9]{4}"), Some("Four digits")])}
                    {input(4, "Track number", [None, Some("numeric"), Some("[0-9]{1,3}"), Some("Up to three digits")])}
                }
                p { class: "tag-hint", "Saving edits the file’s tags, not its audio." }
                if !error.read().is_empty() {
                    p { class: "dialog-error", role: "alert", "{error}" }
                }
                div { class: "actions",
                    button { r#type: "button", onclick: move |_| app.dialog.set(None), "Cancel" }
                    button { r#type: "submit", disabled: working, if busy() == "save" { "Saving…" } else { "Save to File" } }
                }
            }
        }
    }
}

// Other places to search

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Source {
    #[default]
    YouTube,
    Archive,
    SoundCloud,
}

impl Source {
    fn id(self) -> &'static str {
        match self {
            Source::YouTube => "",
            Source::Archive => "archive",
            Source::SoundCloud => "soundcloud",
        }
    }
    fn name(self) -> &'static str {
        match self {
            Source::YouTube => "YouTube Music",
            Source::Archive => "Internet Archive",
            Source::SoundCloud => "SoundCloud",
        }
    }
}

#[component]
pub fn SourcePicker() -> Element {
    let mut app: App = use_context();
    rsx! {
        div { class: "toggle-group source-picker", role: "group", "aria-label": "Where to search",
            for source in [Source::YouTube, Source::Archive, Source::SoundCloud] {
                button { key: "{source.id()}", "aria-pressed": "{(app.care.source)() == source}", onclick: move |_| app.care.source.set(source), "{source.name()}" }
            }
        }
    }
}

/// A song, or an item of the archive with many
#[derive(Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
struct Hit {
    id: String,
    title: String,
    artist: String,
    year: u32,
    duration: f64,
    album: bool,
}

#[derive(Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
struct Piece {
    name: String,
    title: String,
    artist: String,
    extension: String,
    size: f64,
    duration: f64,
}

#[derive(Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
struct Item {
    id: String,
    title: String,
    artist: String,
    year: u32,
    songs: Vec<Piece>,
}

#[component]
pub fn SourceResults(source: Source, query: String) -> Element {
    let app: App = use_context();
    let mut found = use_signal(|| None::<Vec<Hit>>);
    let mut item = use_signal(|| None::<Item>);
    let mut chosen = use_signal(HashSet::<String>::new);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(String::new);
    let mut again = use_signal(|| 0);
    let mut turn = use_signal(|| 0);
    // Later turns make earlier answers worthless
    let mut next = move || {
        turn += 1;
        busy.set(false);
        error.set(String::new());
        *turn.peek()
    };
    // These services are asked once typing stops, not for every letter
    let typed = query.trim().to_string();
    use_effect(use_reactive!(|(source, typed)| {
        let wait = if again() > 0 { 0 } else { 700 };
        let mine = next();
        item.set(None);
        found.set(None);
        if typed.chars().count() < 2 || crate::state::is_link(&typed) {
            return;
        }
        spawn(async move {
            web::sleep(wait).await;
            if *turn.peek() != mine {
                return;
            }
            busy.set(true);
            let answer = ask::<Vec<Hit>>("sourceSearch", [source.id(), &typed]).await;
            if *turn.peek() == mine {
                busy.set(false);
                match answer {
                    Ok(hits) => found.set(Some(hits)),
                    Err(why) => error.set(why),
                }
            }
        });
    }));
    let mut open = move |hit: &Hit| {
        if !hit.album {
            return app.save_from_source(source, &hit.id, Vec::new());
        }
        let (mine, id) = (next(), hit.id.clone());
        busy.set(true);
        spawn(async move {
            let answer = ask::<Item>("sourceSongs", id).await;
            if *turn.peek() == mine {
                busy.set(false);
                match answer {
                    Ok(new) => {
                        chosen.set(new.songs.iter().map(|song| song.name.clone()).collect());
                        item.set(Some(new));
                    }
                    Err(why) => error.set(why),
                }
            }
        });
    };
    let mut flip = move |name: &str| {
        let mut chosen = chosen.write();
        if !chosen.remove(name) {
            chosen.insert(name.into());
        }
    };
    let task = app.care.task.read().is_some();
    let picked = chosen.read().len();
    let length = |seconds: f64| if seconds > 0.0 { time(seconds.round() as u32) } else { String::new() };
    rsx! {
        section { class: "source-results", "aria-label": source.name(),
            div { class: "android-search-status", role: "status", "aria-live": "polite",
                if busy() {
                    if item.read().is_some() || found.read().is_some() { "Loading…" } else { "Searching {source.name()}…" }
                } else if !error.read().is_empty() {
                    span { "{error}" }
                    button { onclick: move |_| again += 1, "Retry" }
                } else if item.read().is_some() {
                } else if let Some(found) = &*found.read() {
                    "{count(found.len(), \"result\")} from {source.name()}"
                } else if source == Source::Archive {
                    "Free concerts and old records. Save to listen."
                } else {
                    "Save songs the artist offers for download."
                }
            }
            if let Some(here) = item() {
                div { class: "source-item",
                    button { class: "btn flat icon", "aria-label": "Back to results", title: "Back to results",
                        onclick: move |_| {
                            next();
                            item.set(None);
                        },
                        Icon { name: "arrow-left" }
                    }
                    RowText { title: "{here.title}", note: dots(&[&here.artist, &number(here.year)]) }
                    button { class: "btn suggested", disabled: picked == 0 || task,
                        onclick: { let id = here.id.clone(); move |_| app.save_from_source(source, &id, chosen.peek().iter().cloned().collect()) },
                        "Save {count(picked, \"Song\")}…"
                    }
                }
                div { class: "boxed-list",
                    for song in here.songs {
                        button { class: "row activatable", role: "checkbox", "aria-checked": "{chosen.read().contains(&song.name)}", key: "{song.name}", onclick: { let name = song.name.clone(); move |_| flip(&name) },
                            span { class: "check", Icon { name: "check" } }
                            RowText { title: "{song.title}", note: dots(&[if song.artist == here.artist { "" } else { &song.artist }, &song.extension.to_uppercase(), &if song.size > 0.0 { size(song.size as u64) } else { String::new() }]) }
                            span { class: "track-dur", {length(song.duration)} }
                        }
                    }
                }
            } else if found.read().as_ref().is_some_and(|found| !found.is_empty()) {
                div { class: "boxed-list",
                    for hit in found().into_iter().flatten() {
                        button { class: "row activatable", key: "{hit.id}", disabled: busy() || (!hit.album && task), onclick: { let hit = hit.clone(); move |_| open(&hit) },
                            i { class: if hit.album { "bi bi-collection row-icon" } else { "bi bi-download row-icon" } }
                            RowText { title: "{hit.title}", note: dots(&[&hit.artist, &number(hit.year)]) }
                            if hit.album {
                                i { class: "bi bi-chevron-right dim-label" }
                            } else {
                                span { class: "track-dur", {length(hit.duration)} }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Song;
    use std::rc::Rc;

    #[test]
    fn the_best_copy_comes_first() {
        let song = |id: &str, format: &str, bitrate: u32, days: u32| Rc::new(Song { id: id.into(), format: format.into(), bitrate, days_since_added: days, ..Song::default() });
        let mut songs = [song("new", "MP3", 320_000, 1), song("old", "MP3", 320_000, 9), song("low", "OGG", 128_000, 50), song("whole", "FLAC", 0, 0)];
        by_quality(&mut songs);
        assert_eq!(songs.map(|song| song.id.clone()), ["whole", "old", "new", "low"]);
    }

    #[test]
    fn a_check_of_the_folders_says_what_matters() {
        let checked = |added, updated, missing: usize, unavailable| Checked { added, updated, moved: 0, missing: vec![String::new(); missing], unavailable };
        assert_eq!(told(&checked(2, 1, 1, 0), true).as_deref(), Some("Music folders: 2 added, 1 updated, 1 missing"));
        assert_eq!(told(&checked(0, 0, 1, 0), true), None);
        assert_eq!(told(&checked(0, 0, 0, 0), false).as_deref(), Some("Library up to date"));
        assert_eq!(told(&checked(0, 0, 0, 1), false).as_deref(), Some("A music folder is missing. Is its drive connected?"));
    }

    #[test]
    fn a_match_fills_in_only_what_it_knows() {
        let fields = ["Old", "Ada", "", "1999", "3"].map(String::from);
        let found = Match { title: "New".into(), album: "First".into(), track_number: 4, ..Match::default() };
        assert_eq!(take_over(&fields, &found), ["New", "Ada", "First", "1999", "4"]);
        // Another match: nothing of the first one stays, but what was typed does
        let mut typed = take_over(&fields, &found);
        let given = Some((fields.clone(), typed.clone()));
        typed[1] = "Bo".into();
        let other = Match { title: "Other".into(), ..Match::default() };
        assert_eq!(take_over(&without(&typed, &given), &other), ["Other", "Bo", "", "1999", "3"]);
        let song = Rc::new(Song { title: "T".into(), artist: "Unknown artist".into(), album: "Singles".into(), ..Song::default() });
        assert_eq!(fields_of(&song), ["T", "", "", "", ""]);
    }

    #[test]
    fn numbers_are_easy_to_read() {
        assert_eq!([thousands(7), thousands(1234), thousands(123_456), thousands(1_000_000)], ["7", "1,234", "123,456", "1,000,000"]);
        assert_eq!([how_long(60), how_long(5400), how_long(864_000)], ["1 minute", "1.5 hours", "10.0 days"]);
    }
}
