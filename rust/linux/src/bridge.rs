//! What the screens ask of the app. Most of it goes on to the core; what needs this computer is here.

use crate::care::{self, Listed};
use crate::choose::{self, What};
use crate::discord::Discord;
use crate::duplicates;
use crate::folders::{self, Folders};
use crate::movein::{keep_secret, COVERS};
use crate::lookup::{self, number, text};
use crate::place::Places;
use crate::sources;
use crate::tags::{self, Temporary};
use crate::tasks::{Tasks, Working};
use crate::updates::Updates;
use gtk::{gio, glib, prelude::*};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::HashSet;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use timbre_core::{Core, Elsewhere, Kind, Song};
use timbre_files::Tags;

pub struct Bridge {
    pub core: Arc<Core>,
    pub places: Places,
    pub app: gtk::Application,
    /// For the user, once the screens are there to show it
    messages: RefCell<Vec<String>>,
    folders: Arc<Mutex<Folders>>,
    /// The list of them as last shown. A check keeps `folders` to itself, and the window doesn't wait for it.
    listed: RefCell<Value>,
    tasks: Arc<Tasks>,
    discord: Arc<Discord>,
    updates: Arc<Updates>,
}

impl Bridge {
    pub fn new(app: &gtk::Application, core: Arc<Core>, places: Places) -> Bridge {
        let folders = Arc::new(Mutex::new(Folders::open(&places.library.join("folders.json"))));
        let kept = fs::read(places.library.join("discord.json")).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
        let discord = Discord::new(&core, &kept);
        let updates = Updates::new(std::env::var_os("APPIMAGE").map(PathBuf::from));
        updates.run(&core);
        core.scrobbling.keep_waiting(places.library.join("scrobbles.json"));
        let bridge = Bridge { core, places, app: app.clone(), messages: RefCell::default(), folders, listed: RefCell::default(), tasks: Arc::default(), discord, updates };
        if let Ok(account) = fs::read_to_string(bridge.lastfm()) {
            if let Err(why) = bridge.core.scrobbling.set(Some(&account)) {
                bridge.say(why);
            }
        }
        bridge
    }

    pub fn say(&self, text: impl Into<String>) {
        self.messages.borrow_mut().push(text.into());
    }

    fn lastfm(&self) -> PathBuf {
        self.places.library.join("lastfm.json")
    }

    /// Saves everything and ends the app, and the music with it
    pub fn quit(&self) {
        self.core.player.pause(true);
        self.tasks.cancel();
        self.core.save();
        self.updates.install();
        self.app.quit();
    }

    /// Answers at once, on the thread that draws the window
    pub fn tell(&self, name: &str, about: &str) -> Result<Value, String> {
        match name {
            "quit" => self.quit(),
            "version" => return Ok(env!("CARGO_PKG_VERSION").into()),
            "checkUpdates" => {
                let (core, updates) = (self.core.clone(), self.updates.clone());
                std::thread::spawn(move || updates.check(&core));
            }
            "discordConnect" => {
                self.discord.connect(&read::<String>(about)?)?;
                self.keep_discord()?;
            }
            "discordDisconnect" => {
                self.discord.disconnect();
                self.keep_discord()?;
            }
            "lastfmDisconnect" => {
                self.core.scrobbling.set(None)?;
                if let Err(why) = fs::remove_file(self.lastfm()) {
                    if why.kind() != std::io::ErrorKind::NotFound {
                        return Err(format!("The Last.fm account could not be removed: {why}"));
                    }
                }
            }
            "state" => {
                let mut state = self.core.tell(name, about)?;
                if let Some(messages) = state["messages"].as_array_mut() {
                    messages.extend(self.messages.borrow_mut().drain(..).map(Value::from));
                }
                state["task"] = self.tasks.text();
                state["discord"] = self.discord.shown();
                state["update"] = self.updates.shown();
                return Ok(state);
            }
            "download" => {
                let choose = Box::new(|name| choose::save_from_afar("Download song", "Download", name, glib::UserDirectory::Music));
                self.core.download_to(read(about)?, Elsewhere { choose, finish: Box::new(tags::tag_download) }, COVERS);
            }
            "folders" => {
                if let Ok(folders) = self.folders.try_lock() {
                    *self.listed.borrow_mut() = folders.list();
                }
                return Ok(self.listed.borrow().clone());
            }
            "removeFolder" => self.folders.try_lock().map_err(|_| "Wait until the music folders are checked.")?.remove(&read::<PathBuf>(about)?)?,
            "cancelTask" => self.tasks.cancel(),
            "place" => return Ok(json!(self.core.place(&read::<String>(about)?))),
            "showFile" => self.show_file(&self.core.place(&read::<String>(about)?).ok_or("This file is not on this device.")?),
            _ => return self.core.tell(name, about),
        }
        Ok(Value::Null)
    }

    fn keep_discord(&self) -> Result<(), String> {
        keep_secret(&self.places.library.join("discord.json"), &self.discord.kept().to_string()).map_err(|why| format!("Your choice could not be kept: {why}"))
    }

    /// In the file manager, or at least its folder
    fn show_file(&self, file: &Path) {
        let (address, folder) = (gio::File::for_path(file).uri(), file.parent().map(gio::File::for_path));
        let about = (vec![address.to_string()], "").to_variant();
        gio::bus_get(gio::BusType::Session, gio::Cancellable::NONE, move |bus| {
            let open = move || drop(folder.map(|folder| open(&folder.uri())));
            let Ok(bus) = bus else { return open() };
            bus.call(Some("org.freedesktop.FileManager1"), "/org/freedesktop/FileManager1", "org.freedesktop.FileManager1", "ShowItems", Some(&about), None, gio::DBusCallFlags::NONE, 5000, gio::Cancellable::NONE, move |done| {
                if done.is_err() {
                    open();
                }
            });
        });
    }

    /// Long work, one at a time. `None` if it was cancelled.
    async fn task(&self, label: String, work: impl FnOnce(&Core, &Working) -> Result<Value, String> + Send + 'static) -> Result<Value, String> {
        let (core, tasks) = (self.core.clone(), self.tasks.clone());
        aside(move || {
            let working = tasks.begin(&label)?;
            match work(&core, &working) {
                Err(_) if working.cancelled() => Ok(Value::Null),
                done => done,
            }
        }).await
    }

    async fn import(&self, about: Value) -> Result<Value, String> {
        let (folder, book) = (about["folder"] == true, about["books"] == true);
        let chosen = if folder { choose::open("Add a music folder", None, What::Folder).await } else { choose::open("Add music", None, What::Files).await };
        if chosen.is_empty() {
            return Ok(Value::Null);
        }
        let (core, folders) = (self.core.clone(), self.folders.clone());
        aside(move || {
            let files = if folder {
                let (files, problems) = folders::walk(&chosen[0], &|| false);
                if files.is_empty() && problems.contains(&chosen[0]) {
                    return Err("This folder could not be read.".into());
                }
                folders.lock().unwrap().add(&chosen[0], book)?;
                files
            } else {
                chosen
            };
            let added = core.add_files(&files, book, COVERS, |_| true)?;
            folders.lock().unwrap().remember(&files)?;
            Ok(json!([added.songs.len(), added.lost]))
        }).await
    }

    async fn save_audio(&self, about: Value) -> Result<Value, String> {
        let song: Song = serde_json::from_value(about["song"].clone()).map_err(|why| why.to_string())?;
        let format = about["format"].as_str().unwrap_or_default().to_string();
        let (core, wanted, kind) = (self.core.clone(), song.clone(), format.clone());
        let name = aside(move || core.export_name(wanted, &kind)).await?;
        let Some(place) = choose::save("Save audio", None, &name, glib::UserDirectory::Downloads).await else { return Ok(false.into()) };
        if self.core.place(&song.id).is_some_and(|own| own == place) {
            return Err("Choose a new filename to preserve the original.".into());
        }
        let core = self.core.clone();
        aside(move || {
            write_beside(&place, |new, file| {
                core.export_song(file, song.clone(), &format)?;
                if song.kind == Kind::Youtube && format == "Original" {
                    tags::tag_download(&song, new);
                }
                Ok(())
            })
        }).await
    }

    async fn repair(&self, about: Value) -> Result<Value, String> {
        let [id, kind, format] = ["id", "kind", "format"].map(|name| about[name].as_str().unwrap_or_default().to_string());
        let (song, file) = own_song(&self.core, &id)?;
        if song.book {
            return Err("Audiobooks cannot be repaired.".into());
        }
        let folders = self.folders.clone();
        self.task(format!("Repairing {}", song.title), move |core, working| {
            let new = care::repair(&file, &kind, &format, song.duration, working)?;
            let title = format!("{} ({})", song.title, if kind == "enhance" { "Enhanced" } else { "Restored" });
            if let Err(why) = tags::save(&new, Tags { title, ..tags::of(&song) }) {
                eprintln!("Could not tag the repaired song: {why}");
            }
            add_again(core, &folders, new)
        }).await
    }

    async fn save_from_source(&self, about: Value) -> Result<Value, String> {
        let [provider, id] = ["provider", "id"].map(|name| about[name].as_str().unwrap_or_default().to_string());
        let names: Vec<String> = serde_json::from_value(about["names"].clone()).unwrap_or_default();
        let Some(folder) = choose::open("Choose where to save", Some("Save Here"), What::Folder).await.pop() else { return Ok(Value::Null) };
        let folders = self.folders.clone();
        self.task("Saving music".into(), move |core, working| sources::save(core, &folders, &folder, &provider, &id, &names, working)).await
    }

    /// Takes its time, without holding up the window
    pub async fn ask(&self, name: &str, about: String) -> Result<Value, String> {
        let core = self.core.clone();
        match name {
            "import" => self.import(read(&about)?).await,
            "saveAudio" => self.save_audio(read(&about)?).await,
            "exportLibrary" => {
                let about: Value = read(&about)?;
                let ids: Vec<String> = serde_json::from_value(about["ids"].clone()).unwrap_or_default();
                let format = about["format"].as_str().unwrap_or_default().to_string();
                let Some(place) = choose::save("Export library", None, "Timbre library.zip", glib::UserDirectory::Downloads).await else { return Ok(false.into()) };
                aside(move || write_beside(&place, |_, file| core.export_library(file, &ids, &format))).await
            }
            "copyLibrary" => {
                let Some(place) = choose::save("Save a copy of the library", None, "Timbre library copy.zip", glib::UserDirectory::Documents).await else { return Ok(false.into()) };
                aside(move || write_beside(&place, |_, file| core.copy_library(file))).await
            }
            "checkFolders" => {
                let folders = self.folders.clone();
                // By itself it doesn't get in the way of something else
                if read::<bool>(&about)? && self.tasks.busy() {
                    return Ok(Value::Null);
                }
                self.task("Checking music folders".into(), move |core, working| folders::check(core, &folders, working)).await
            }
            "duplicates" => {
                self.task("Listening for duplicate songs".into(), |core, working| {
                    let files: Vec<duplicates::File> = library_files(core, true).into_iter().map(|(id, path, length)| duplicates::File { id, path, length }).collect();
                    duplicates::find(&files, working).map(|(groups, failed)| json!({ "groups": groups, "failed": failed }))
                }).await
            }
            "checkFiles" => {
                let history = self.places.library.join("file-checks.json");
                self.task("Checking files for damage".into(), move |core, working| care::check(&library_files(core, false), &history, working)).await
            }
            "repair" => self.repair(read(&about)?).await,
            "tagSearch" => {
                let about: Value = read(&about)?;
                aside(move || lookup::search(&core, &own_song(&core, about["id"].as_str().unwrap_or_default())?.0, about["query"].as_str().unwrap_or_default())).await
            }
            "tagDetails" => aside(move || lookup::details(&core, &read::<String>(&about)?)).await,
            "tagWrite" => {
                let (about, folders): (Value, _) = (read(&about)?, self.folders.clone());
                aside(move || {
                    let (song, file) = own_song(&core, about["id"].as_str().unwrap_or_default())?;
                    if song.book {
                        return Err("Tags can be changed for songs saved on this device.".into());
                    }
                    tags::save(&file, wanted(&about["tags"]))?;
                    add_again(&core, &folders, file)
                }).await
            }
            "sourceSearch" => {
                let [provider, query]: [String; 2] = read(&about)?;
                aside(move || sources::search(&core, &provider, &query)).await
            }
            "sourceSongs" => aside(move || sources::songs(&core, &read::<String>(&about)?)).await,
            "sourceSave" => self.save_from_source(read(&about)?).await,
            "removeSongs" => {
                let about: Value = read(&about)?;
                let ids: HashSet<String> = serde_json::from_value(about["ids"].clone()).unwrap_or_default();
                let (instead, trash, folders) = (about["instead"].as_str().map(String::from), about["trash"] == true, self.folders.clone());
                let away = |file: &Path| gio::File::for_path(file).trash(gio::Cancellable::NONE).map_err(|_| "This file could not be moved to the trash.".to_string());
                aside(move || folders::forget(&core, &folders, &ids, instead.as_deref(), away, trash)).await.map(Value::from)
            }
            "lastfmConnect" => {
                let keys: Value = serde_json::from_str(&about).unwrap_or_default();
                let address = aside(move || core.lastfm_connect(keys["key"].as_str().unwrap_or_default(), keys["secret"].as_str().unwrap_or_default())).await?;
                open(&address)?;
                Ok(Value::Null)
            }
            "lastfmFinish" => {
                let account = aside(move || core.lastfm_finish()).await?;
                keep_secret(&self.lastfm(), &json!(account).to_string()).map_err(|_| "Connected, but only until Timbre closes: the account could not be kept.")?;
                Ok(Value::Null)
            }
            _ => {
                let name = name.to_string();
                aside(move || core.ask(&name, &about)).await
            }
        }
    }
}

/// A song of the library that is a file, with its place
fn own_song(core: &Core, id: &str) -> Result<(Song, PathBuf), String> {
    Some(()).and_then(|()| Some((core.song(id)?, core.place(id)?))).ok_or("Choose a song saved on this device.".into())
}

/// One entry for each file: an audiobook's chapters share one, and its length isn't that of a chapter
fn library_files(core: &Core, music: bool) -> Vec<Listed> {
    let mut seen = HashSet::new();
    let files = core.own_files().into_iter().filter(|(song, _)| !(music && song.book));
    files.filter(|(_, file)| seen.insert(file.clone())).map(|(song, file)| (song.id, file, if song.end_time > 0.0 { 0.0 } else { song.duration })).collect()
}

/// Reads a file that Timbre itself wrote. The next check of the folders need not look at it.
fn add_again(core: &Core, folders: &Mutex<Folders>, file: PathBuf) -> Result<Value, String> {
    let files = [file];
    let added = core.add_files(&files, false, COVERS, |_| true)?;
    folders.lock().unwrap_or_else(|broken| broken.into_inner()).remember(&files)?;
    added.songs.first().map(|song| json!(song.title)).ok_or("The file was written, but could not be read again.".into())
}

/// What was typed into the fields for the tags, and what a match knew beside that
fn wanted(tags: &Value) -> Tags {
    let line = |name: &str| text(&tags[name], 500);
    Tags { title: line("title"), artist: line("artist"), album: line("album"), album_artist: line("albumArtist"), isrc: line("isrc"),
        year: number(&tags["year"], 9999), track: number(&tags["trackNumber"], 999), disc: number(&tags["discNumber"], 99) }
}

/// On another thread, so the window goes on
async fn aside<T: Send + 'static>(work: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    gio::spawn_blocking(work).await.unwrap_or(Err("Something went wrong inside Timbre.".into()))
}

/// In the browser
fn open(address: &str) -> Result<(), String> {
    gio::AppInfo::launch_default_for_uri(address, gio::AppLaunchContext::NONE).map_err(|why: glib::Error| format!("The browser could not be opened: {why}"))
}

fn read<T: serde::de::DeserializeOwned>(about: &str) -> Result<T, String> {
    serde_json::from_str(about).map_err(|why| format!("Timbre didn't understand itself: {why}"))
}

/// Writes a file under another name first, so what was there before is only replaced by something whole.
/// The answer is no when the user cancelled it.
fn write_beside(place: &Path, write: impl FnOnce(&Path, File) -> Result<(), String>) -> Result<Value, String> {
    let said = |why: std::io::Error| match why.kind() {
        std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::ReadOnlyFilesystem => "Timbre does not have permission to save there.".to_string(),
        _ => format!("Could not save the file: {why}"),
    };
    let new = Temporary(tags::beside(place, &place.extension().unwrap_or_default().to_string_lossy()));
    match write(&new.0, File::create(&new.0).map_err(said)?) {
        Err(why) if why == "Export cancelled" => return Ok(false.into()),
        done => done?,
    }
    File::open(&new.0).and_then(|file| file.sync_all()).and_then(|()| fs::rename(&new.0, place)).map_err(said)?;
    Ok(true.into())
}
