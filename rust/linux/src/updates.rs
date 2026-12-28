//! Fetches newer versions of the AppImage. A new one takes the place of the old one when Timbre ends.

use crate::lookup::AGENT;
use crate::place::TRIAL;
use crate::tags::Temporary;
use gtk::glib;
use serde_json::{json, Value};
use std::fs::{self, File, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use timbre_core::Core;

/// The release marked as the latest one. Those of the Android app are never marked so.
const LATEST: &str = "latest/download/latest-linux.yml";
const RELEASES: &str = "https://github.com/lutralutraq77/Timbre/releases";

struct State {
    status: &'static str,
    message: String,
    ready: Option<Temporary>,
}

pub struct Updates {
    state: Mutex<State>,
    /// The AppImage that runs
    program: Option<PathBuf>,
    /// The address where the releases are
    releases: String,
}

#[derive(Debug, PartialEq)]
struct Newest {
    version: String,
    file: String,
    /// SHA-512, in Base64
    sum: String,
}

fn numbers(version: &str) -> Option<[u32; 3]> {
    let parts: Vec<u32> = version.split('.').map(|part| part.parse().ok()).collect::<Option<_>>()?;
    parts.try_into().ok()
}

/// Reads `latest-linux.yml`, the way electron-builder writes it for today's app
fn newest(text: &str) -> Option<Newest> {
    let value = |name: &str| text.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix(':')).map(|value| value.trim().trim_matches(['\'', '"']).to_string());
    let newest = Newest { version: value("version")?, file: value("path")?, sum: value("sha512")? };
    let plain = newest.file.ends_with(".AppImage") && newest.file.bytes().all(|letter| letter.is_ascii_alphanumeric() || b"-_.".contains(&letter));
    (plain && numbers(&newest.version).is_some()).then_some(newest)
}

fn sum(file: &Path) -> Option<String> {
    let mut sum = glib::Checksum::new(glib::ChecksumType::Sha512)?;
    let (mut open, mut piece) = (File::open(file).ok()?, vec![0; 1 << 17]);
    loop {
        match std::io::Read::read(&mut open, &mut piece).ok()? {
            0 => break,
            size => sum.update(&piece[..size]),
        }
    }
    Some(glib::base64_encode(&sum.digest()).into())
}

impl Updates {
    pub fn new(program: Option<PathBuf>) -> Arc<Updates> {
        let program = program.filter(|program| !TRIAL && program.is_file());
        let (status, message) = match &program {
            Some(_) => ("idle", "Automatic updates enabled"),
            None if TRIAL => ("unavailable", "Trial versions do not update themselves."),
            None => ("unavailable", "Automatic updates require the installed AppImage."),
        };
        Arc::new(Updates { state: Mutex::new(State { status, message: message.into(), ready: None }), program, releases: RELEASES.into() })
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|broken| broken.into_inner())
    }

    fn set(&self, status: &'static str, message: String) {
        let mut state = self.state();
        (state.status, state.message) = (status, message);
    }

    /// For the screens
    pub fn shown(&self) -> Value {
        let state = self.state();
        json!({ "message": state.message, "busy": !["idle", "current", "error"].contains(&state.status) })
    }

    /// Looks soon after the start and every six hours
    pub fn run(self: &Arc<Self>, core: &Arc<Core>) {
        if self.program.is_none() {
            return;
        }
        let (mine, core) = (self.clone(), Arc::downgrade(core));
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(15));
            while let Some(core) = core.upgrade() {
                mine.check(&core);
                drop(core);
                std::thread::sleep(Duration::from_secs(6 * 60 * 60));
            }
        });
    }

    /// Takes as long as the download, so not on the thread that draws the window
    pub fn check(&self, core: &Core) {
        let Some(program) = &self.program else { return };
        {
            let mut state = self.state();
            if ["checking", "downloading", "ready"].contains(&state.status) {
                return;
            }
            (state.status, state.message) = ("checking", "Checking for updates…".into());
        }
        if self.look(core, program).is_none() {
            self.set("error", "Could not check or download updates. Check your connection, then retry.".into());
        }
    }

    fn look(&self, core: &Core, program: &Path) -> Option<()> {
        let answer = core.fetch(&format!("{}/{LATEST}", self.releases), AGENT).filter(|answer| answer.status == 200)?;
        let newest = newest(&String::from_utf8(answer.bytes).ok()?)?;
        if numbers(&newest.version) <= numbers(env!("CARGO_PKG_VERSION")) {
            self.set("current", "Timbre is up to date".into());
            return Some(());
        }
        self.set("downloading", format!("Downloading Timbre {}…", newest.version));
        // Beside the old one, so that it can take its place in one step
        let new = Temporary::new(program.with_file_name(".timbre-update.AppImage"));
        core.fetch_file(&format!("{}/download/v{}/{}", self.releases, newest.version, newest.file), AGENT, &new.0, |come, all| {
            if let Some(all) = all.filter(|all| *all > 0) {
                self.set("downloading", format!("Downloading update: {}%", come * 100 / all));
            }
            true
        }).ok()?;
        if sum(&new.0)? != newest.sum {
            return None;
        }
        fs::set_permissions(&new.0, Permissions::from_mode(0o755)).ok()?;
        File::open(&new.0).and_then(|file| file.sync_all()).ok()?;
        self.set("ready", format!("Timbre {} is ready. It will install when you choose Quit Timbre.", newest.version));
        self.state().ready = Some(new);
        Some(())
    }

    /// When Timbre ends
    pub fn install(&self) {
        let new = self.state().ready.take();
        if let (Some(new), Some(program)) = (new, &self.program) {
            if let Err(why) = fs::rename(&new.0, program) {
                eprintln!("The update could not be installed: {why}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    #[test]
    fn the_list_of_a_release_is_read() {
        let text = "version: 2.1.0\nfiles:\n  - url: other.AppImage\n    sha512: no==\n    size: 5\npath: Timbre-2.1.0-x86_64.AppImage\nsha512: abc==\nreleaseDate: '2026-12-28T00:00:00.000Z'\n";
        assert_eq!(newest(text), Some(Newest { version: "2.1.0".into(), file: "Timbre-2.1.0-x86_64.AppImage".into(), sum: "abc==".into() }));
        assert_eq!(newest(&text.replace("Timbre-2.1.0-x86_64", "../x")), None);
        assert_eq!(newest("version: 3-beta\npath: a.AppImage\nsha512: a"), None);
        assert!(numbers("2.10.0") > numbers("2.9.9") && numbers("1.3.0") < numbers("2.0.0"));
    }

    #[test]
    fn a_new_version_replaces_the_old_one_only_at_the_end() {
        let folder = std::env::temp_dir().join(format!("timbre-updates-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let (old, new) = (folder.join("Timbre.AppImage"), folder.join("new"));
        fs::write(&old, "old").unwrap();
        fs::write(&new, "abc").unwrap();
        assert_eq!(sum(&new).unwrap(), "3a81oZNherrMQXNJriBBMRLm+k6JqX6iCp7u5ktV05ohkpkqJ0/BqDa6PCOj/uu9RU1EI2Q86A4qmslPpUyknw==");
        let updates = Updates::new(Some(old.clone()));
        updates.state().ready = Some(Temporary::new(new.clone()));
        assert_eq!(fs::read(&old).unwrap(), b"old");
        updates.install();
        assert_eq!(fs::read(&old).unwrap(), b"abc");
        assert!(!new.exists());
        fs::remove_dir_all(folder).unwrap();
        assert_eq!(Updates::new(None).shown()["busy"], true);
    }

    #[test]
    fn an_update_is_fetched_and_checked_before_it_counts() {
        let folder = std::env::temp_dir().join(format!("timbre-fetched-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let program = folder.join("Timbre.AppImage");
        fs::write(&program, "old").unwrap();
        let core = Core::start(&folder.join("library"), &folder.join("scratch")).unwrap();
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let releases = format!("http://{}", server.local_addr().unwrap());
        std::thread::spawn(move || {
            for line in server.incoming() {
                let (mut line, mut asked) = (line.unwrap(), [0; 4096]);
                let size = line.read(&mut asked).unwrap();
                let asked = String::from_utf8_lossy(&asked[..size]).into_owned();
                let list = |version: &str| format!("version: {version}\npath: New.AppImage\nsha512: 3a81oZNherrMQXNJriBBMRLm+k6JqX6iCp7u5ktV05ohkpkqJ0/BqDa6PCOj/uu9RU1EI2Q86A4qmslPpUyknw==\n");
                let answer = match asked.split(' ').nth(1).unwrap() {
                    "/good/latest/download/latest-linux.yml" => list("99.0.0"),
                    "/good/download/v99.0.0/New.AppImage" => "abc".into(),
                    "/bad/latest/download/latest-linux.yml" => list("99.0.0"),
                    "/bad/download/v99.0.0/New.AppImage" => "abd".into(),
                    "/old/latest/download/latest-linux.yml" => list("1.0.0"),
                    other => panic!("{other}"),
                };
                write!(line, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}", answer.len()).unwrap();
            }
        });
        let check = |place: &str| {
            let state = Mutex::new(State { status: "idle", message: String::new(), ready: None });
            let updates = Updates { state, program: Some(program.clone()), releases: format!("{releases}/{place}") };
            updates.check(&core);
            let status = updates.state().status;
            updates.install();
            (status, fs::read_to_string(&program).unwrap(), fs::metadata(&program).unwrap().permissions().mode() & 0o777)
        };
        assert_eq!((check("old").0, check("bad").0, check("bad").1), ("current", "error", "old".into()));
        assert!(!folder.join(".timbre-update.AppImage").exists());
        assert_eq!(check("good"), ("ready", "abc".into(), 0o755));
        fs::remove_dir_all(folder).unwrap();
    }
}
