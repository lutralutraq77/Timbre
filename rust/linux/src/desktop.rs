//! Media keys, and the player that the desktop shows in its panel and on the lock screen (MPRIS)

use crate::covers;
use crate::place::{ID, NAME};
use gtk::{gio, glib, prelude::*};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use timbre_core::{Core, Song, Status};

const PATH: &str = "/org/mpris/MediaPlayer2";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";
const ABOUT: &str = r#"<node>
<interface name="org.mpris.MediaPlayer2">
  <method name="Raise"/><method name="Quit"/>
  <property name="CanQuit" type="b" access="read"/><property name="CanRaise" type="b" access="read"/><property name="HasTrackList" type="b" access="read"/>
  <property name="Identity" type="s" access="read"/><property name="DesktopEntry" type="s" access="read"/>
  <property name="SupportedUriSchemes" type="as" access="read"/><property name="SupportedMimeTypes" type="as" access="read"/>
</interface>
<interface name="org.mpris.MediaPlayer2.Player">
  <method name="Next"/><method name="Previous"/><method name="Pause"/><method name="PlayPause"/><method name="Stop"/><method name="Play"/>
  <method name="Seek"><arg name="Offset" type="x" direction="in"/></method>
  <method name="SetPosition"><arg name="TrackId" type="o" direction="in"/><arg name="Position" type="x" direction="in"/></method>
  <method name="OpenUri"><arg name="Uri" type="s" direction="in"/></method>
  <signal name="Seeked"><arg name="Position" type="x"/></signal>
  <property name="PlaybackStatus" type="s" access="read"/><property name="LoopStatus" type="s" access="readwrite"/><property name="Rate" type="d" access="readwrite"/>
  <property name="Shuffle" type="b" access="readwrite"/><property name="Metadata" type="a{sv}" access="read"/><property name="Volume" type="d" access="readwrite"/>
  <property name="Position" type="x" access="read"/><property name="MinimumRate" type="d" access="read"/><property name="MaximumRate" type="d" access="read"/>
  <property name="CanGoNext" type="b" access="read"/><property name="CanGoPrevious" type="b" access="read"/><property name="CanPlay" type="b" access="read"/>
  <property name="CanPause" type="b" access="read"/><property name="CanSeek" type="b" access="read"/><property name="CanControl" type="b" access="read"/>
</interface></node>"#;

/// What the buttons outside the window can do
#[derive(Clone)]
pub struct Actions {
    pub core: Arc<Core>,
    pub show: Rc<dyn Fn()>,
    pub quit: Rc<dyn Fn()>,
}

fn micro(seconds: f64) -> i64 {
    (seconds * 1e6) as i64
}

/// MPRIS wants a path as the name of a song
fn track_path(song: &Song) -> glib::variant::ObjectPath {
    let id: String = song.id.bytes().map(|byte| if byte.is_ascii_alphanumeric() { char::from(byte).to_string() } else { format!("_{byte:02x}") }).collect();
    format!("/io/github/lutralutraq77/timbre/song/{id}").try_into().unwrap_or_else(|_| "/".to_string().try_into().unwrap())
}

fn metadata(status: &Status, picture: Option<String>) -> HashMap<String, glib::Variant> {
    let mut about = HashMap::new();
    let Some(song) = &status.song else { return about };
    let mut put = |name: &str, value: glib::Variant| drop(about.insert(name.to_string(), value));
    put("mpris:trackid", track_path(song).to_variant());
    put("xesam:title", song.title.to_variant());
    put("xesam:artist", vec![song.artist.clone()].to_variant());
    if !song.album.is_empty() {
        put("xesam:album", song.album.to_variant());
    }
    if status.duration > 0.0 {
        put("mpris:length", micro(status.duration).to_variant());
    }
    if let Some(picture) = picture {
        put("mpris:artUrl", picture.to_variant());
    }
    about
}

fn property(core: &Core, name: &str, picture: impl FnOnce() -> Option<String>) -> Option<glib::Variant> {
    let status = core.player.glance();
    let (shuffle, repeat, _) = core.player.choices();
    let has = status.song.is_some();
    Some(match name {
        "CanQuit" | "CanRaise" | "CanControl" => true.to_variant(),
        "HasTrackList" => false.to_variant(),
        "Identity" => NAME.to_variant(),
        "DesktopEntry" => ID.to_variant(),
        "SupportedUriSchemes" | "SupportedMimeTypes" => Vec::<String>::new().to_variant(),
        "PlaybackStatus" => (if !has { "Stopped" } else if status.playing { "Playing" } else { "Paused" }).to_variant(),
        "LoopStatus" => (match serde_json::json!(repeat).as_str() { Some("one") => "Track", Some("all") => "Playlist", _ => "None" }).to_variant(),
        "Rate" | "MinimumRate" | "MaximumRate" => 1.0.to_variant(),
        "Shuffle" => shuffle.to_variant(),
        "Metadata" => metadata(&status, picture()).to_variant(),
        "Volume" => core.player.volume().to_variant(),
        "Position" => micro(status.elapsed).to_variant(),
        "CanGoNext" | "CanGoPrevious" | "CanPlay" | "CanPause" => has.to_variant(),
        "CanSeek" => (status.duration > 0.0).to_variant(),
        _ => return None,
    })
}

fn change(core: &Core, name: &str, value: &glib::Variant) -> bool {
    let done = match name {
        "Volume" => value.get::<f64>().map(|volume| {
            let volume = volume.clamp(0.0, 1.0);
            // Remembered here too, because the window can be closed
            core.tell("volume", &volume.to_string()).and_then(|_| core.tell("save", &serde_json::json!({ "volume": volume }).to_string()))
        }),
        "Shuffle" => value.get::<bool>().map(|on| core.tell("choose", &format!(r#"{{"shuffle":{on}}}"#))),
        "LoopStatus" => value.str().map(|how| core.tell("choose", &format!(r#"{{"repeat":"{}"}}"#, match how { "Track" => "one", "Playlist" => "all", _ => "off" }))),
        "Rate" => Some(Ok(serde_json::Value::Null)),
        _ => None,
    };
    done.is_some_and(|done| done.is_ok())
}

fn act(actions: &Actions, name: &str, about: &glib::Variant) {
    let player = &actions.core.player;
    let status = player.glance();
    match name {
        "Raise" => (actions.show)(),
        "Quit" => (actions.quit)(),
        "Next" => player.next(),
        "Previous" => player.previous(),
        "Play" => player.pause(false),
        "Pause" | "Stop" => player.pause(true),
        "PlayPause" => player.toggle(),
        "Seek" => if let Some((by,)) = about.get::<(i64,)>() {
            let to = status.elapsed + by as f64 / 1e6;
            // Beyond the end means the next song
            if status.duration > 0.0 && to >= status.duration { player.next() } else { player.seek(to.max(0.0)) }
        },
        "SetPosition" => if let Some((song, to)) = about.get::<(glib::variant::ObjectPath, i64)>() {
            // An order for a song that has ended counts for nothing
            let same = status.song.as_deref().is_some_and(|playing| track_path(playing) == song);
            let to = to as f64 / 1e6;
            if same && (0.0..=status.duration).contains(&to) {
                player.seek(to);
            }
        },
        _ => {}
    }
}

/// The address of the cover, for other programs: one from a file is made small and kept first
fn picture(core: &Core, covers: &std::path::Path) -> Option<String> {
    let song = core.player.glance().song?;
    if song.artwork.starts_with("https://") {
        return Some(song.artwork.clone());
    }
    let file = covers::cover(&song.id, &core.place(&song.id)?, covers)?;
    Some(gio::File::for_path(file).uri().into())
}

/// Tells the desktop about the player, for as long as the app runs
pub fn follow(actions: Actions, covers: PathBuf) {
    let about = gio::DBusNodeInfo::for_xml(ABOUT).expect("the description is right");
    let (shared, name) = (Rc::new(covers), format!("org.mpris.MediaPlayer2.{}", if crate::place::TRIAL { "timbre_trial" } else { "timbre" }));
    let ready = move |bus: gio::DBusConnection, _: &str| {
        // The cover is looked for once for each song
        let known: Rc<RefCell<(String, Option<String>)>> = Rc::default();
        let look = { let (core, covers) = (actions.core.clone(), shared.clone()); move || {
            let id = core.player.glance().song.map(|song| song.id.clone() + &song.artwork).unwrap_or_default();
            if known.borrow().0 != id {
                *known.borrow_mut() = (id, picture(&core, &covers));
            }
            known.borrow().1.clone()
        } };
        for name in ["org.mpris.MediaPlayer2", PLAYER] {
            let (actions, reads, writes, look) = (actions.clone(), actions.core.clone(), actions.core.clone(), look.clone());
            let done = bus.register_object(PATH, &about.lookup_interface(name).expect("it is described above"))
                .method_call(move |_, _, _, _, method, about, call| {
                    act(&actions, method, &about);
                    call.return_value(None);
                })
                .property(move |_, _, _, _, name| property(&reads, name, &look).unwrap_or(false.to_variant()))
                .set_property(move |_, _, _, _, name, value| change(&writes, name, &value))
                .build();
            if let Err(why) = done {
                return eprintln!("The media keys are not available: {why}");
            }
        }
        let (core, mut before) = (actions.core.clone(), HashMap::<&str, glib::Variant>::new());
        let mut place = (0.0, Instant::now(), false);
        glib::timeout_add_local(Duration::from_millis(500), move || {
            let mut changed = HashMap::<String, glib::Variant>::new();
            for name in ["PlaybackStatus", "LoopStatus", "Shuffle", "Metadata", "Volume", "CanGoNext", "CanGoPrevious", "CanPlay", "CanPause", "CanSeek"] {
                let Some(now) = property(&core, name, &look) else { continue };
                // A dictionary has no order, so its text is no use for telling two apart
                if before.get(name).is_none_or(|old| if name == "Metadata" { old.get::<HashMap<String, glib::Variant>>() != now.get() } else { *old != now }) {
                    changed.insert(name.into(), now.clone());
                    before.insert(name, now);
                }
            }
            let status = core.player.glance();
            let expected = place.0 + if place.2 { place.1.elapsed().as_secs_f64() } else { 0.0 };
            let jumped = !changed.contains_key("Metadata") && (status.elapsed - expected).abs() > 1.5;
            place = (status.elapsed, Instant::now(), status.playing);
            if !changed.is_empty() {
                let _ = bus.emit_signal(None, PATH, "org.freedesktop.DBus.Properties", "PropertiesChanged", Some(&(PLAYER, changed, Vec::<String>::new()).to_variant()));
            }
            if jumped {
                let _ = bus.emit_signal(None, PATH, PLAYER, "Seeked", Some(&(micro(status.elapsed),).to_variant()));
            }
            glib::ControlFlow::Continue
        });
    };
    gio::bus_own_name(gio::BusType::Session, &name, gio::BusNameOwnerFlags::NONE, ready, |_, _| {}, |_, _| {});
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_volume_from_the_desktop_is_remembered() {
        let home = std::env::temp_dir().join(format!("timbre-desktop-{}", std::process::id()));
        let core = Core::start(&home.join("library"), &home.join("scratch")).unwrap();
        assert!(change(&core, "Volume", &0.25.to_variant()));
        assert_eq!(core.player.volume(), 0.25);
        assert_eq!(core.tell("library", "null").unwrap()["settings"]["volume"], 0.25);
    }
}
