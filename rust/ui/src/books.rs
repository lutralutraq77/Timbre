//! Audiobooks and local files

use crate::data::file_of;
use crate::music::size_or;
use crate::parts::*;
use crate::state::{App, Place};
use dioxus::prelude::*;

#[component]
pub fn Books() -> Element {
    let app: App = use_context();
    let books = (app.books)();
    let reading = books.iter().find(|b| b.percent > 0 && b.percent < 100).or_else(|| books.iter().find(|b| b.percent < 100)).cloned();
    rsx! {
        section { "data-screen-label": "Audiobooks", class: "page wide-page",
            if books.is_empty() {
                div { class: "status-page",
                    Icon { name: "headphones" }
                    h1 { class: "title-1", "No Audiobooks" }
                    p { "Import M4B or other audio files." }
                    button { class: "btn pill suggested", onclick: move |_| app.import(false, true), "Import Audiobooks…" }
                }
            } else {
                h1 { class: "title-2 page-title", "Audiobooks" }
                if let Some(book) = reading {
                    div { class: "boxed-list continue-card",
                        div { class: "row",
                            div { class: "continue-cover", Cover { src: "{book.artwork}", icon: "book" } }
                            div { class: "row-text",
                                span { class: "caption-heading", "Continue Listening" }
                                button { class: "link-button row-title", "data-touch": "1", onclick: { let id = book.id.clone(); move |_| app.go(Place::Book(id.clone())) }, "{book.title}" }
                                span { class: "row-subtitle", {dots(&[&book.author, &read_by(&book.narrator, "read by ")])} }
                                div { class: "progress-line",
                                    Level { percent: book.percent as f64 }
                                    span { class: "dim-label numeric", "Chapter {book.at_chapter + 1} of {book.chapters.len()} · {book.minutes_left} min left" }
                                }
                            }
                            button { class: "btn pill suggested", onclick: { let chapter = book.chapters[book.at_chapter].clone(); move |_| app.play_with_its_album(&chapter) },
                                Icon { name: "play-fill" }
                                if book.percent > 0 { "Resume" } else { "Start" }
                            }
                        }
                    }
                }
                div { class: "book-grid",
                    for book in books {
                        div { class: "book-card", key: "{book.id}", onclick: { let id = book.id.clone(); move |_| app.go(Place::Book(id.clone())) },
                            div { class: "cover book-cover", Cover { src: "{book.artwork}", icon: "book" } }
                            div { class: "card-title", "{book.title}" }
                            div { class: "card-subtitle", "{book.author}" }
                            Level { percent: book.percent as f64, done: book.percent >= 100 }
                            div { class: "card-subtitle numeric",
                                match book.percent {
                                    0 => format!("{} min", book.minutes),
                                    1..100 => format!("{} min left", book.minutes_left),
                                    _ => "Finished".into(),
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn read_by(narrator: &str, words: &str) -> String {
    if narrator.is_empty() { String::new() } else { format!("{words}{narrator}") }
}

#[component]
pub fn BookPage(id: String) -> Element {
    let app: App = use_context();
    let Some(book) = app.books.read().iter().find(|b| b.id == id).cloned() else { return rsx! {} };
    let current = app.queue.read().current().map(|s| s.id.clone());
    let next = book.chapters[book.at_chapter].clone();
    let about = dots(&[&read_by(&book.narrator, "Read by "), &format!("{} min", book.minutes), &format!("{} chapters", book.chapters.len()), book.chapters[0].format_name()]);
    rsx! {
        section { "data-screen-label": "Audiobook", class: "page",
            div { class: "hero",
                div { class: "hero-cover book-cover", Cover { src: "{book.artwork}", icon: "book" } }
                div { class: "hero-text",
                    h1 { class: "title-1", "{book.title}" }
                    div { class: "hero-subtitle", "{book.author}" }
                    div { class: "dim-label", "{about}" }
                    div { class: "progress-line",
                        Level { percent: book.percent as f64 }
                        span { class: "dim-label numeric", "{book.minutes_left} min left" }
                    }
                    div { class: "button-row",
                        button { class: "btn pill suggested", onclick: move |_| app.play_with_its_album(&next),
                            Icon { name: "play-fill" }
                            match book.percent {
                                0 => "Start listening",
                                1..100 => "Resume",
                                _ => "Play again",
                            }
                        }
                        button { class: "btn pill", onclick: move |_| app.say("No embedded cover found in this file"), "Load Cover from File" }
                    }
                }
            }
            h2 { class: "group-title", "Chapters" }
            div { class: "boxed-list track-list",
                for (index , chapter) in book.chapters.iter().cloned().enumerate() {
                    div { class: "row track-row activatable", key: "{chapter.id}",
                        "data-current": "{current.as_ref() == Some(&chapter.id)}", "data-past": "{index < book.at_chapter && current.as_ref() != Some(&chapter.id)}",
                        onclick: { let chapter = chapter.clone(); move |_| app.play_with_its_album(&chapter) },
                        span { class: "track-num", "{index + 1}" }
                        span { class: "row-text", span { class: "row-title", "{chapter.title}" } }
                        span { class: "track-dur", {time(chapter.seconds)} }
                    }
                }
            }
        }
    }
}

#[component]
pub fn Files() -> Element {
    let app: App = use_context();
    let mut chosen = use_signal(|| None::<String>);
    let files: Vec<_> = app.songs.read().iter().filter(|s| !s.online).map(|s| (file_of(s), s.clone())).collect();
    let folder_of = |file: &str| file.rsplit_once('/').map_or("", |f| f.0).to_string();
    let mut folders: Vec<String> = files.iter().map(|(file, _)| folder_of(file)).collect();
    folders.sort();
    folders.dedup();
    let current = chosen().filter(|c| folders.contains(c)).or_else(|| folders.first().cloned()).unwrap_or_default();
    let here: Vec<_> = files.iter().filter(|(file, _)| folder_of(file) == current).cloned().collect();
    let name = |path: &str| path.rsplit('/').next().unwrap_or(path).to_string();
    let narrow = app.narrow();
    rsx! {
        section { "data-screen-label": "Local files", class: "page",
            div { class: "page-heading",
                div {
                    h1 { class: "title-2", "Local Files" }
                    div { class: "dim-label numeric", if !folders.is_empty() { {count(here.len(), "file")} } }
                }
                button { class: "btn suggested", "data-touch": "1", onclick: move |_| app.import(false, false), "Add Folder…" }
            }
            p { class: "dim-label body-text", "Files stay where they are." }
            if folders.is_empty() {
                div { class: "status-page compact",
                    Icon { name: "folder2-open" }
                    h2 { class: "title-2", "No Folders" }
                    p { "Add a folder to see its files." }
                }
            } else {
                div { class: "local-layout", style: if narrow { "grid-template-columns: 1fr;" } else { "grid-template-columns: 220px 1fr;" },
                    if !narrow {
                        nav { class: "boxed-list folder-list", "aria-label": "Folders",
                            for folder in folders {
                                button { class: "row activatable", key: "{folder}", "aria-current": if folder == current { "page" }, title: "{folder}",
                                    onclick: { let folder = folder.clone(); move |_| chosen.set(Some(folder.clone())) },
                                    i { class: "bi bi-folder row-icon" }
                                    span { class: "row-text", span { class: "row-title", {name(&folder)} } }
                                    span { class: "dim-label numeric", {files.iter().filter(|(file, _)| file.starts_with(&format!("{folder}/"))).count().to_string()} }
                                }
                            }
                        }
                    }
                    div { class: "local-files",
                        div { class: "dim-label local-path", title: "{current}", "{current}" }
                        div { class: "boxed-list",
                            for (file , song) in here {
                                button { class: "row activatable", key: "{song.id}", onclick: { let song = song.clone(); move |_| app.play_with_its_album(&song) },
                                    i { class: "bi bi-music-note row-icon" }
                                    span { class: "row-text", span { class: "row-title", {name(&file)} } }
                                    span { class: "track-fmt", "{song.format_name()}" }
                                    span { class: "dim-label numeric local-size", {size_or(&song, "—")} }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
