//! What the screens ask of the app. Most of it goes on to the core; what needs this computer is here.

use crate::choose::{self, What};
use crate::folders::{self, Folders};
use crate::movein::{keep_secret, COVERS};
use crate::place::Places;
use crate::tags::{self, Temporary};
use crate::tasks::Tasks;
use gtk::{gio, glib, prelude::*};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use timbre_core::{Core, Elsewhere, Kind, Song};

pub struct Bridge {
    pub core: Arc<Core>,
    pub places: Places,
    pub app: gtk::Application,
    /// For the user, once the screens are there to show it
    messages: RefCell<Vec<String>>,
    folders: Arc<Mutex<Folders>>,
    tasks: Arc<Tasks>,
}

impl Bridge {
    pub fn new(app: &gtk::Application, core: Arc<Core>, places: Places) -> Bridge {
        let folders = Arc::new(Mutex::new(Folders::open(&places.library.join("folders.json"))));
        let bridge = Bridge { core, places, app: app.clone(), messages: RefCell::default(), folders, tasks: Arc::default() };
        if let Ok(account) = std::fs::read_to_string(bridge.lastfm()) {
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
        self.core.save();
        self.app.quit();
    }

    /// Answers at once, on the thread that draws the window
    pub fn tell(&self, name: &str, about: &str) -> Result<Value, String> {
        match name {
            "quit" => self.quit(),
            "version" => return Ok(env!("CARGO_PKG_VERSION").into()),
            "releases" => open("https://github.com/lutralutraq77/Timbre/releases")?,
            "lastfmDisconnect" => {
                self.core.scrobbling.set(None)?;
                if let Err(why) = std::fs::remove_file(self.lastfm()) {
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
                return Ok(state);
            }
            "download" => {
                let choose = Box::new(|name| choose::save_from_afar("Download song", "Download", name, glib::UserDirectory::Music));
                self.core.download_to(read(about)?, Elsewhere { choose, finish: Box::new(tags::tag_download) }, COVERS);
            }
            "folders" => return Ok(self.folders().list()),
            "removeFolder" => {
                self.folders().remove(&read::<PathBuf>(about)?)?;
                return Ok(self.folders().list());
            }
            "cancelTask" => self.tasks.cancel(),
            "place" => return Ok(json!(self.core.place(&read::<String>(about)?))),
            "showFile" => self.show_file(&self.core.place(&read::<String>(about)?).ok_or("This file is not on this device.")?),
            _ => return self.core.tell(name, about),
        }
        Ok(Value::Null)
    }

    fn folders(&self) -> std::sync::MutexGuard<'_, Folders> {
        self.folders.lock().unwrap_or_else(|broken| broken.into_inner())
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
    async fn task(&self, label: String, work: impl FnOnce(&Core, &crate::tasks::Working) -> Result<Value, String> + Send + 'static) -> Result<Value, String> {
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
            "removeSongs" => {
                let about: Value = read(&about)?;
                let ids: std::collections::HashSet<String> = serde_json::from_value(about["ids"].clone()).unwrap_or_default();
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
