//! What the screens ask of the app. Most of it goes on to the core; what needs this computer is here.

use crate::movein::keep_secret;
use crate::place::Places;
use gtk::{gio, glib, prelude::*};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::Arc;
use timbre_core::Core;

pub struct Bridge {
    pub core: Arc<Core>,
    pub places: Places,
    pub app: gtk::Application,
    /// For the user, once the screens are there to show it
    messages: RefCell<Vec<String>>,
}

impl Bridge {
    pub fn new(app: &gtk::Application, core: Arc<Core>, places: Places) -> Bridge {
        let bridge = Bridge { core, places, app: app.clone(), messages: RefCell::default() };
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
                return Ok(state);
            }
            _ => return self.core.tell(name, about),
        }
        Ok(Value::Null)
    }

    /// Takes its time, without holding up the window
    pub async fn ask(&self, name: &str, about: String) -> Result<Value, String> {
        let core = self.core.clone();
        match name {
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
