//! Remembers the user's music folders and finds what changed in them. Nothing in them is ever changed here.

use crate::movein::{keep_secret, COVERS};
use crate::tasks::Working;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::UNIX_EPOCH;
use timbre_core::{Core, Song};

#[derive(Clone, Debug, PartialEq)]
pub struct Folder {
    pub path: PathBuf,
    /// What is in it are audiobooks
    pub book: bool,
}

/// Size and date: enough to notice a change
type Signature = String;

#[derive(Default)]
pub struct Folders {
    file: PathBuf,
    pub folders: Vec<Folder>,
    signatures: BTreeMap<PathBuf, Signature>,
    /// Files that the user removed from the library
    ignored: BTreeSet<PathBuf>,
}

/// What a look at the folders and the files of the library found
#[derive(Debug, Default, PartialEq)]
struct Found {
    fresh: Vec<PathBuf>,
    changed: Vec<PathBuf>,
    missing: Vec<PathBuf>,
    moved: Vec<(PathBuf, PathBuf)>,
    unavailable: Vec<PathBuf>,
    states: HashMap<PathBuf, Signature>,
}

fn signature(about: &fs::Metadata) -> Signature {
    let changed = about.modified().ok().and_then(|time| time.duration_since(UNIX_EPOCH).ok()).unwrap_or_default();
    format!("{}:{}", about.len(), changed.as_millis())
}

/// The audio files in a folder, and the folders that couldn't be read: files in those are not gone
pub fn walk(folder: &Path, cancelled: &dyn Fn() -> bool) -> (Vec<PathBuf>, Vec<PathBuf>) {
    fn within(folder: &Path, cancelled: &dyn Fn() -> bool, files: &mut Vec<PathBuf>, problems: &mut Vec<PathBuf>) {
        if cancelled() {
            return;
        }
        let Ok(entries) = fs::read_dir(folder) else { return problems.push(folder.into()) };
        let mut entries: Vec<_> = entries.flatten().collect();
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            // A link could lead round in a circle
            let Ok(kind) = entry.file_type() else { continue };
            if entry.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            if kind.is_dir() {
                within(&entry.path(), cancelled, files, problems);
            } else if kind.is_file() && timbre_files::is_audio(&entry.file_name().to_string_lossy()) {
                files.push(entry.path());
            }
        }
    }
    let (mut files, mut problems) = (Vec::new(), Vec::new());
    within(folder, cancelled, &mut files, &mut problems);
    (files, problems)
}

impl Folders {
    /// In the format of the app before this one
    pub fn open(file: &Path) -> Folders {
        let data: Value = fs::read(file).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
        let folders = data["folders"].as_array().into_iter().flatten().filter_map(|folder| {
            let path = PathBuf::from(folder["path"].as_str()?);
            path.is_absolute().then_some(Folder { path, book: folder["book"] == true })
        }).collect();
        let signatures = data["signatures"].as_object().into_iter().flatten().filter_map(|(path, state)| Some((path.into(), state.as_str()?.into()))).collect();
        let ignored = data["ignored"].as_array().into_iter().flatten().filter_map(|path| Some(path.as_str()?.into())).collect();
        Folders { file: file.into(), folders, signatures, ignored }
    }

    pub fn list(&self) -> Value {
        self.folders.iter().map(|folder| json!({ "path": folder.path, "book": folder.book })).collect()
    }

    fn save(&self) -> Result<(), String> {
        let signatures: serde_json::Map<String, Value> = self.signatures.iter().filter_map(|(path, state)| Some((path.to_str()?.into(), state.clone().into()))).collect();
        let ignored: Vec<_> = self.ignored.iter().filter_map(|path| path.to_str()).collect();
        let text = json!({ "folders": self.list(), "signatures": signatures, "ignored": ignored }).to_string();
        keep_secret(&self.file, &text).map_err(|why| format!("The music folders could not be saved: {why}"))
    }

    pub fn add(&mut self, path: &Path, book: bool) -> Result<(), String> {
        // One that is inside another of the same kind needs no entry of its own
        if !self.folders.iter().any(|folder| folder.book == book && path.starts_with(&folder.path)) {
            self.folders.retain(|folder| folder.path != path && !(folder.book == book && folder.path.starts_with(path)));
            self.folders.push(Folder { path: path.into(), book });
        }
        self.ignored.retain(|file| !file.starts_with(path));
        self.save()
    }

    pub fn remove(&mut self, path: &Path) -> Result<(), String> {
        self.folders.retain(|folder| folder.path != path);
        self.save()
    }

    /// The user doesn't want these in the library
    pub fn ignore(&mut self, files: &[PathBuf]) -> Result<(), String> {
        for file in files {
            self.signatures.remove(file);
            self.ignored.insert(file.clone());
        }
        self.save()
    }

    /// The library has these as they are now
    pub fn remember(&mut self, files: &[PathBuf]) -> Result<(), String> {
        for file in files {
            if let Ok(about) = fs::metadata(file) {
                self.signatures.insert(file.clone(), signature(&about));
            }
            self.ignored.remove(file);
        }
        self.save()
    }

    /// The nearest one
    fn of(&self, file: &Path) -> Option<&Folder> {
        self.folders.iter().filter(|folder| file.starts_with(&folder.path)).max_by_key(|folder| folder.path.as_os_str().len())
    }

    /// What the nearest folder of the user holds
    pub fn is_book(&self, file: &Path) -> Option<bool> {
        self.of(file).map(|folder| folder.book)
    }

    /// `library` holds the files that Timbre knows
    fn look(&self, library: &BTreeSet<PathBuf>, cancelled: &dyn Fn() -> bool) -> Found {
        let mut found = Found::default();
        let (mut there, mut problems) = (BTreeSet::new(), Vec::new());
        for folder in &self.folders {
            let (files, bad) = walk(&folder.path, cancelled);
            // A drive that isn't connected often leaves an empty folder
            if files.is_empty() && (bad.contains(&folder.path) || library.iter().any(|file| file.starts_with(&folder.path))) {
                found.unavailable.push(folder.path.clone());
                problems.push(folder.path.clone());
            } else {
                problems.extend(bad);
            }
            there.extend(files);
        }
        for file in library.union(&there) {
            let about = fs::metadata(file);
            if let Ok(about) = &about {
                found.states.insert(file.clone(), signature(about));
            }
            if library.contains(file) {
                let gone = about.as_ref().is_err_and(|why| [std::io::ErrorKind::NotFound, std::io::ErrorKind::NotADirectory].contains(&why.kind()));
                if gone {
                    let known = self.of(file).is_some() || file.parent().is_some_and(Path::exists);
                    if known && !problems.iter().any(|problem| file.starts_with(problem)) {
                        found.missing.push(file.clone());
                    }
                } else if self.signatures.get(file).is_some_and(|old| found.states.get(file).is_some_and(|new| new != old)) {
                    found.changed.push(file.clone());
                }
            } else if about.is_ok_and(|about| about.len() > 0) && !self.ignored.contains(file) {
                found.fresh.push(file.clone());
            }
        }
        // A file that got another name or folder keeps its size and date, so one that fits exactly is the same
        let key = |file: &PathBuf, state: &Signature| (file.extension().unwrap_or_default().to_ascii_lowercase(), state.clone());
        let mut gone: HashMap<_, Vec<PathBuf>> = HashMap::new();
        for file in &found.missing {
            if let Some(state) = self.signatures.get(file) {
                gone.entry(key(file, state)).or_default().push(file.clone());
            }
        }
        let mut come: HashMap<_, Vec<PathBuf>> = HashMap::new();
        for file in &found.fresh {
            come.entry(key(file, &found.states[file])).or_default().push(file.clone());
        }
        for (key, from) in gone {
            if let ([from], Some([to])) = (&from[..], come.get(&key).map(|files| &files[..])) {
                found.moved.push((from.clone(), to.clone()));
            }
        }
        found.missing.retain(|file| !found.moved.iter().any(|(from, _)| from == file));
        found.fresh.retain(|file| !found.moved.iter().any(|(_, to)| to == file));
        found
    }
}

/// Brings the library in line with the files. Songs whose files are gone are only reported.
pub fn check(core: &Core, folders: &Mutex<Folders>, working: &Working) -> Result<Value, String> {
    let mut library: BTreeMap<PathBuf, Vec<Song>> = BTreeMap::new();
    for (song, file) in core.own_files() {
        library.entry(file).or_default().push(song);
    }
    let mut folders = folders.lock().unwrap_or_else(|broken| broken.into_inner());
    let found = folders.look(&library.keys().cloned().collect(), &|| working.cancelled());
    if working.cancelled() {
        return Ok(Value::Null);
    }
    if !found.moved.is_empty() {
        core.files_moved(&found.moved);
    }
    for (from, to) in &found.moved {
        folders.signatures.remove(from);
        folders.signatures.insert(to.clone(), found.states[to].clone());
    }
    // Files that came before Timbre kept track of changes are taken as they are
    for file in library.keys() {
        if let (false, Some(state)) = (folders.signatures.contains_key(file), found.states.get(file)) {
            folders.signatures.insert(file.clone(), state.clone());
        }
    }
    let total = found.changed.len() + found.fresh.len();
    let (mut before, mut counts) = (0, [0; 2]);
    for (kind, files) in [&found.changed, &found.fresh].into_iter().enumerate() {
        for book in [false, true] {
            let is_book = |file: &PathBuf| library.get(file).and_then(|songs| songs.first()).map_or_else(|| folders.is_book(file).unwrap_or(false), |song| song.book);
            let files: Vec<PathBuf> = files.iter().filter(|file| is_book(file) == book).cloned().collect();
            let mut reached = 0;
            let added = core.add_files(&files, book, COVERS, |at| {
                let go_on = working.at(before + at, total);
                reached = at + usize::from(go_on);
                go_on
            })?;
            before += files.len();
            counts[kind] += added.songs.len();
            folders.remember(&files[..reached.min(files.len())])?;
        }
    }
    folders.save()?;
    let missing: Vec<&String> = found.missing.iter().flat_map(|file| &library[file]).map(|song| &song.id).collect();
    Ok(json!({ "added": counts[1], "updated": counts[0], "moved": found.moved.len(), "missing": missing, "unavailable": found.unavailable.len() }))
}

/// Adds a folder that the user chose, with everything in it
pub fn import(core: &Core, folders: &Mutex<Folders>, folder: &Path, book: bool) -> Result<Value, String> {
    let (files, problems) = walk(folder, &|| false);
    if files.is_empty() && problems.iter().any(|problem| problem == folder) {
        return Err("This folder could not be read.".into());
    }
    let mut watched = folders.lock().unwrap_or_else(|broken| broken.into_inner());
    watched.add(folder, book)?;
    // A folder of books can be inside a folder of music
    let books: BTreeSet<PathBuf> = files.iter().filter(|file| watched.is_book(file).unwrap_or(book)).cloned().collect();
    drop(watched);
    add(core, folders, &files, |file| books.contains(file))
}

/// Gives how many songs came, and how many files could not be read
pub fn add(core: &Core, folders: &Mutex<Folders>, files: &[PathBuf], is_book: impl Fn(&Path) -> bool) -> Result<Value, String> {
    let mut counts = [0; 2];
    for book in [false, true] {
        let some: Vec<PathBuf> = files.iter().filter(|file| is_book(file) == book).cloned().collect();
        let added = core.add_files(&some, book, COVERS, |_| true)?;
        counts[0] += added.songs.len();
        counts[1] += added.lost;
    }
    folders.lock().unwrap_or_else(|broken| broken.into_inner()).remember(files)?;
    Ok(json!(counts))
}

/// Removes songs from the library. Their files stay, or go to the trash.
pub fn forget(core: &Core, folders: &Mutex<Folders>, ids: &HashSet<String>, instead: Option<&str>, trash: impl Fn(&Path) -> Result<(), String>, to_trash: bool) -> Result<(), String> {
    let all = core.own_files();
    let files: Vec<PathBuf> = all.iter().filter(|(song, _)| ids.contains(&song.id)).map(|(_, file)| file.clone()).collect();
    if to_trash {
        for file in &files {
            if all.iter().any(|(song, other)| other == file && !ids.contains(&song.id)) {
                return Err("This file belongs to an audiobook with several chapters.".into());
            }
            trash(file)?;
        }
    }
    folders.lock().unwrap_or_else(|broken| broken.into_inner()).ignore(&files)?;
    core.remove_songs(ids, instead);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tasks::Tasks;

    struct Desk {
        home: PathBuf,
        core: Core,
        folders: Mutex<Folders>,
        tasks: Tasks,
    }

    fn desk(name: &str) -> Desk {
        let home = std::env::temp_dir().join(format!("timbre-folders-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        fs::create_dir_all(home.join("music/deep")).unwrap();
        let core = Core::start(&home.join("library"), &home.join("scratch")).unwrap();
        let mut folders = Folders::open(&home.join("folders.json"));
        folders.add(&home.join("music"), false).unwrap();
        Desk { core, folders: Mutex::new(folders), tasks: Tasks::default(), home }
    }

    /// A WAV file with silence: so many hundredths of a second
    fn song(path: &Path, length: u32) {
        let count = length * 80 * 2;
        let mut bytes = b"RIFF".to_vec();
        bytes.extend((36 + count).to_le_bytes());
        bytes.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x80\x3e\0\0\x02\0\x10\0data");
        bytes.extend(count.to_le_bytes());
        bytes.resize(bytes.len() + count as usize, 0);
        fs::write(path, bytes).unwrap();
    }

    impl Desk {
        fn check(&self) -> Value {
            check(&self.core, &self.folders, &self.tasks.begin("Checking").unwrap()).unwrap()
        }
        fn titles(&self) -> Vec<String> {
            let mut all: Vec<String> = self.core.own_files().into_iter().map(|(song, _)| song.title).collect();
            all.sort();
            all
        }
    }

    #[test]
    fn new_changed_moved_and_missing_files_are_noticed() {
        let desk = desk("noticed");
        let music = desk.home.join("music");
        song(&music.join("One.wav"), 100);
        song(&music.join("deep/Two.wav"), 200);
        song(&music.join(".hidden.wav"), 100);
        fs::write(music.join("notes.txt"), "no music").unwrap();
        assert_eq!(desk.check(), json!({ "added": 2, "updated": 0, "moved": 0, "missing": [], "unavailable": 0 }));
        assert_eq!(desk.titles(), ["One", "Two"]);
        assert_eq!(desk.check()["added"], 0);

        let one = desk.core.own_files().into_iter().find(|(song, _)| song.title == "One").unwrap().0.id;
        fs::rename(music.join("One.wav"), music.join("deep/Uno.wav")).unwrap();
        song(&music.join("deep/Two.wav"), 300);
        let report = desk.check();
        assert_eq!((&report["added"], &report["updated"], &report["moved"], &report["missing"]), (&json!(0), &json!(1), &json!(1), &json!([])));
        assert_eq!(desk.core.place(&one), Some(music.join("deep/Uno.wav")));
        assert!(desk.core.own_files().iter().any(|(song, _)| song.title == "Two" && song.duration.round() == 3.0));

        fs::remove_file(music.join("deep/Uno.wav")).unwrap();
        assert_eq!(desk.check()["missing"], json!([one]));
        // An unplugged drive leaves an empty folder: nothing in it is gone
        fs::rename(&music, desk.home.join("elsewhere")).unwrap();
        fs::create_dir(&music).unwrap();
        let report = desk.check();
        assert_eq!((&report["missing"], &report["unavailable"]), (&json!([]), &json!(1)));
        assert_eq!(desk.core.own_files().len(), 2);
    }

    #[test]
    fn books_inside_a_folder_of_music_stay_books() {
        let desk = desk("books-inside");
        let music = desk.home.join("music");
        song(&music.join("One.wav"), 100);
        song(&music.join("deep/Book.wav"), 200);
        let books = || desk.core.own_files().into_iter().filter(|(song, _)| song.book).map(|(song, _)| song.title).collect::<Vec<_>>();
        assert_eq!(import(&desk.core, &desk.folders, &music.join("deep"), true).unwrap(), json!([1, 0]));
        assert_eq!(books(), ["Book"]);
        assert_eq!(import(&desk.core, &desk.folders, &music, false).unwrap(), json!([2, 0]));
        assert_eq!((books(), desk.core.own_files().len()), (vec!["Book".to_string()], 2));
    }

    #[test]
    fn a_removed_song_stays_away_until_its_folder_is_added_again() {
        let desk = desk("removed");
        let music = desk.home.join("music");
        for (name, length) in [("One.wav", 100), ("Two.wav", 200)] {
            song(&music.join(name), length);
        }
        desk.check();
        let id = |title: &str| desk.core.own_files().into_iter().find(|(song, _)| song.title == title).unwrap().0.id;
        let trash = |file: &Path| fs::remove_file(file).map_err(|why| why.to_string());
        forget(&desk.core, &desk.folders, &[id("One")].into(), None, trash, false).unwrap();
        assert!(music.join("One.wav").exists());
        assert_eq!((desk.check()["added"].clone(), desk.titles()), (json!(0), vec!["Two".to_string()]));
        // Also after starting again
        *desk.folders.lock().unwrap() = Folders::open(&desk.home.join("folders.json"));
        assert_eq!(desk.check()["added"], 0);
        desk.folders.lock().unwrap().add(&music, false).unwrap();
        assert_eq!(desk.check()["added"], 1);
        forget(&desk.core, &desk.folders, &[id("Two")].into(), None, trash, true).unwrap();
        assert!(!music.join("Two.wav").exists());
        assert_eq!(desk.titles(), ["One"]);
    }

    #[test]
    fn a_folder_inside_another_needs_no_entry() {
        let desk = desk("nested");
        let mut folders = desk.folders.lock().unwrap();
        let music = desk.home.join("music");
        folders.add(&music.join("deep"), false).unwrap();
        folders.add(&music.join("deep"), true).unwrap();
        folders.add(&desk.home, false).unwrap();
        assert_eq!(folders.folders, [Folder { path: music.join("deep"), book: true }, Folder { path: desk.home.clone(), book: false }]);
        assert!(folders.of(&music.join("deep/a.wav")).unwrap().book && !folders.of(&music.join("a.wav")).unwrap().book);
    }
}
