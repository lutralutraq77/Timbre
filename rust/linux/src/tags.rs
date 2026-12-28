//! Writes tags into the user's own files, so that an interruption can't damage them

use crate::ffmpeg;
use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Mutex, MutexGuard};
use timbre_core::Song;
use timbre_files::{write_tags, Tags, TAGGED};

fn ending(path: &Path) -> String {
    path.extension().unwrap_or_default().to_string_lossy().to_lowercase()
}

/// A file beside this one that nobody else uses. Folders are looked through without those with a dot.
pub fn beside(path: &Path, ending: &str) -> PathBuf {
    let id = timbre_files::new_id().unwrap_or_default().replace(':', "-");
    path.with_file_name(format!(".timbre-{id}.{ending}"))
}

/// The files that are being written now
static UNDER_WAY: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());

fn under_way() -> MutexGuard<'static, BTreeSet<PathBuf>> {
    UNDER_WAY.lock().unwrap_or_else(|broken| broken.into_inner())
}

/// A file that goes away again, unless it got another name in time
pub struct Temporary(pub PathBuf);
impl Temporary {
    pub fn new(path: PathBuf) -> Temporary {
        under_way().insert(path.clone());
        Temporary(path)
    }
}
impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
        under_way().remove(&self.0);
    }
}

/// When Timbre ends, nobody else takes these away
pub fn clear() {
    for path in under_way().iter() {
        let _ = fs::remove_file(path);
    }
}

/// What the library knows about a song
pub fn of(song: &Song) -> Tags {
    let artist = if ["Unknown artist", "YouTube"].contains(&song.artist.as_str()) { "" } else { &song.artist };
    let album = if song.album == "Singles" { "" } else { &song.album };
    Tags { title: song.title.clone(), artist: artist.into(), album: album.into(), year: song.year as u32, track: song.track_number as u32, ..Tags::default() }
}

/// Without line breaks and the like, and no longer than programs expect
pub fn clean(tags: Tags) -> Result<Tags, String> {
    let text = |text: String, most: usize| text.chars().map(|letter| if letter < ' ' { ' ' } else { letter }).collect::<String>().trim().chars().take(most).collect::<String>();
    let number = |number: u32, most: u32| if number <= most { number } else { 0 };
    let tags = Tags { title: text(tags.title, 500), artist: text(tags.artist, 500), album: text(tags.album, 500), year: number(tags.year, 9999), track: number(tags.track, 999),
        album_artist: text(tags.album_artist, 500), disc: number(tags.disc, 99), isrc: text(tags.isrc, 20) };
    if tags.title.is_empty() { Err("Enter a title.".into()) } else { Ok(tags) }
}

/// A tagged copy replaces the file in one step
pub fn save(file: &Path, tags: Tags) -> Result<(), String> {
    let tags = clean(tags)?;
    let kind = ending(file);
    if !TAGGED.contains(&kind.as_str()) && kind != "webm" {
        return Err(format!("{} files cannot store tags.", if kind.is_empty() { "THIS".into() } else { kind.to_uppercase() }));
    }
    let target = file.canonicalize().map_err(|_| "This local file was moved or deleted. Import it again.")?;
    let said = |why: std::io::Error| match why.kind() {
        ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => "Timbre does not have permission to change this file.".into(),
        ErrorKind::StorageFull => "There is not enough free space to write the tags safely.".into(),
        _ => format!("The tags could not be written: {why}"),
    };
    let look = || fs::metadata(&target).and_then(|about| Ok((about.len(), about.modified()?, about.permissions())));
    let before = look().map_err(said)?;
    let new = Temporary::new(beside(&target, &kind));
    // Asked first, because the errors below don't say why
    File::create(&new.0).map_err(said)?;
    if kind == "webm" { webm(&target, &new.0, &tags)? } else { write_tags(&target, &new.0, &tags)? }
    fs::set_permissions(&new.0, before.2.clone()).and_then(|()| File::open(&new.0)?.sync_all()).map_err(said)?;
    if look().map_err(said)? != before {
        return Err("The file changed while its tags were being written. Try again.".into());
    }
    fs::rename(&new.0, &target).map_err(said)
}

/// FFmpeg copies the sound beside new tags
fn webm(from: &Path, to: &Path, tags: &Tags) -> Result<(), String> {
    let number = |number: u32| if number > 0 { number.to_string() } else { String::new() };
    let mut fields = vec![("title", tags.title.clone()), ("artist", tags.artist.clone()), ("album", tags.album.clone()), ("date", number(tags.year)), ("track", number(tags.track))];
    fields.extend([("album_artist", tags.album_artist.clone()), ("disc", number(tags.disc)), ("ISRC", tags.isrc.clone())].into_iter().filter(|(_, value)| !value.is_empty()));
    let fields: Vec<String> = fields.into_iter().map(|(name, value)| format!("{name}={value}")).collect();
    let (Some(from), Some(to)) = (from.to_str(), to.to_str()) else { return Err("The name of this file is no text.".into()) };
    let mut arguments = vec!["-loglevel", "error", "-y", "-i", from, "-map", "0", "-c", "copy"];
    fields.iter().for_each(|field| arguments.extend(["-metadata", field]));
    arguments.extend(["-f", "webm", to]);
    let done = ffmpeg::run(&arguments, &AtomicBool::new(false), |_| {})?;
    if done.good { Ok(()) } else { Err("The tags could not be written to this WebM file.".into()) }
}

/// Songs from YouTube come without tags. One that can't be tagged is still a song.
pub fn tag_download(song: &Song, file: &Path) {
    if let Err(why) = save(file, of(song)) {
        eprintln!("Could not tag the saved song: {why}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn nothing_half_written_stays_behind() {
        let folder = std::env::temp_dir().join(format!("timbre-temporary-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let [ended, going] = ["ended", "going"].map(|name| Temporary::new(folder.join(name)));
        for file in [&ended, &going] {
            fs::write(&file.0, "half").unwrap();
        }
        drop(ended);
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
        assert!(under_way().contains(&going.0));
        // `clear` would take those of the other tests too
        let place = going.0.clone();
        drop(going);
        assert!(!place.exists() && !under_way().contains(&place));
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_song_gets_its_tags_in_place() {
        let folder = std::env::temp_dir().join(format!("timbre-save-tags-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        for name in ["a.webm", "a.mp3"] {
            let path = folder.join(name);
            let done = ffmpeg::run(&["-loglevel", "error", "-y", "-f", "lavfi", "-i", "sine=440:duration=1", path.to_str().unwrap()], &AtomicBool::new(false), |_| {}).unwrap();
            assert!(done.good, "{}", done.said);
            fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
            save(&path, Tags { title: " New\nname ".into(), artist: "Ada".into(), year: 2001, ..Tags::default() }).unwrap();
            let info = timbre_files::read(File::open(&path).unwrap(), name).unwrap();
            assert_eq!((info.title.as_str(), info.artist.as_str(), info.year), ("New name", "Ada", 2001), "{name}");
            assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o640);
            assert_eq!(save(&path, Tags::default()).unwrap_err(), "Enter a title.");
        }
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 2, "nothing is left behind");
        fs::write(folder.join("a.aac"), "").unwrap();
        assert_eq!(save(&folder.join("a.aac"), Tags { title: "T".into(), ..Tags::default() }).unwrap_err(), "AAC files cannot store tags.");
        fs::remove_dir_all(folder).unwrap();
    }
}
