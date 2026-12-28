//! Makes audio files with FFmpeg and compares what is read from them with what `ffprobe` finds, which
//! today's app uses. Needs `ffmpeg` and `ffprobe`.

use serde_json::Value;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::Command;
use timbre_files::{import, read, songs, usage, About, Info};
use timbre_library::{Kind, Song};

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let path = std::env::temp_dir().join(format!("timbre-files-{}-{name}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        Folder(path)
    }

    /// Runs FFmpeg in the folder. The last word is the file it makes.
    fn make(&self, words: &str) -> PathBuf {
        let words: Vec<&str> = words.split(' ').collect();
        let run = Command::new("ffmpeg").current_dir(&self.0).args(["-hide_banner", "-loglevel", "error", "-y"]).args(&words).output().expect("ffmpeg is installed");
        assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
        self.0.join(words.last().unwrap())
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const TONE: &str = "-f lavfi -i sine=frequency=440:duration=7.3:sample_rate=44100 -ac 2";
const TAGS: &str = "-metadata title=Naïve -metadata artist=Björk -metadata album=Début -metadata date=1993-07-05 -metadata track=3/11 -metadata genre=Pop -metadata composer=Someone";

fn ours(path: &Path) -> Info {
    read(File::open(path).unwrap(), path.file_name().unwrap().to_str().unwrap()).unwrap()
}

fn ffprobe(path: &Path) -> Value {
    let run = Command::new("ffprobe").args(["-v", "quiet", "-show_format", "-show_streams", "-show_chapters", "-of", "json"]).arg(path).output().expect("ffprobe is installed");
    serde_json::from_slice(&run.stdout).unwrap()
}

/// Compares everything today's app takes from `ffprobe`. Lengths may differ by `leeway` seconds.
fn same_as_today(path: &Path, leeway: f64) -> Info {
    let (info, theirs) = (ours(path), ffprobe(path));
    let name = path.file_name().unwrap().to_string_lossy();
    let sound = theirs["streams"].as_array().unwrap().iter().find(|stream| stream["codec_type"] == "audio").unwrap();
    let tag = |key: &str| {
        // Ogg files keep them with the sound
        let all = [&theirs["format"]["tags"], &sound["tags"]];
        let found = all.iter().filter_map(|tags| tags.as_object()).flatten().find(|(name, _)| name.eq_ignore_ascii_case(key));
        found.and_then(|(_, value)| value.as_str()).unwrap_or_default().to_owned()
    };
    let number = |value: &Value| value.as_str().map_or(value.as_f64(), |text| text.parse().ok()).unwrap_or(0.0);
    assert_eq!(info.title, tag("title"), "title of {name}");
    assert_eq!(info.artist, tag("artist"), "artist of {name}");
    assert_eq!(info.album, tag("album"), "album of {name}");
    assert_eq!(info.genre, tag("genre"), "genre of {name}");
    assert_eq!(info.year, tag("date").get(..4).map_or(0, |year| year.parse().unwrap()), "year of {name}");
    assert_eq!(info.track, tag("track").split('/').next().unwrap().parse().unwrap_or(0), "track of {name}");
    assert_eq!(info.sample_rate as f64, number(&sound["sample_rate"]), "sample rate of {name}");
    assert_eq!(info.channels as f64, number(&sound["channels"]), "channels of {name}");
    assert_eq!(info.bytes as f64, number(&theirs["format"]["size"]), "size of {name}");
    let seconds = number(&theirs["format"]["duration"]);
    assert!((info.seconds - seconds).abs() <= leeway, "length of {name}: {} instead of {seconds}", info.seconds);
    let bitrate = number(&theirs["format"]["bit_rate"]);
    assert!((info.bitrate as f64 / bitrate - 1.0).abs() < 0.02 + leeway / seconds, "bitrate of {name}: {} instead of {bitrate}", info.bitrate);
    let chapters = theirs["chapters"].as_array().unwrap();
    assert_eq!(info.chapters.len(), chapters.len(), "chapters of {name}");
    for (ours, theirs) in info.chapters.iter().zip(chapters) {
        assert_eq!(ours.title, theirs["tags"]["title"].as_str().unwrap_or_default(), "{name}");
        assert!((ours.start - number(&theirs["start_time"])).abs() < 0.002, "start of {ours:?} in {name}, {theirs}");
        assert!((ours.end - number(&theirs["end_time"])).abs() < 0.002, "end of {ours:?} in {name}, {theirs}");
    }
    info
}

#[test]
fn every_format_is_read_as_today() {
    let folder = Folder::new("formats");
    for (codec, file) in [
        ("-b:a 192k", "constant.mp3"),
        ("-q:a 4", "varying.mp3"),
        ("-c:a aac", "song.m4a"),
        ("-c:a aac -movflags +faststart", "front.m4a"),
        ("-c:a aac", "song.mp4"),
        ("-c:a flac", "song.flac"),
        ("-c:a libvorbis", "song.ogg"),
        ("-c:a libopus", "song.opus"),
        ("-c:a pcm_s16le", "song.wav"),
        ("-c:a libopus", "song.webm"),
    ] {
        let path = folder.make(&format!("{TONE} {TAGS} {codec} {file}"));
        let info = same_as_today(&path, 0.06);
        assert_eq!((info.title.as_str(), info.year, info.track), ("Naïve", 1993, 3), "{file}");
        // FFmpeg writes no composer into a WAV file
        assert_eq!(info.narrator, if file.ends_with("wav") { "" } else { "Someone" }, "{file}");
    }
    // Such a file has no tags and doesn't say how long it is. FFmpeg guesses from the bitrate, we count.
    let info = ours(&folder.make(&format!("{TONE} -c:a aac song.aac")));
    assert_eq!((info.title.as_str(), info.sample_rate, info.channels), ("", 44100, 2));
    assert!((info.seconds - 7.3).abs() < 0.06, "{}", info.seconds);
}

/// FFmpeg writes a half second one second too late into Opus files, so no chapter begins there
const BOOK: &str = ";FFMETADATA1
title=The Long Way
artist=An Author
album=The Long Way
genre=Audiobook
description=About a road.
[CHAPTER]
TIMEBASE=1/1000
START=0
END=2000
title=Één
[CHAPTER]
TIMEBASE=1/1000
START=2000
END=4250
title=日本
[CHAPTER]
TIMEBASE=1/1000
START=4250
END=7300
title=The end
";

#[test]
fn a_book_becomes_its_chapters() {
    let folder = Folder::new("book");
    fs::write(folder.0.join("book.txt"), BOOK).unwrap();
    for file in ["book.m4b", "book.mp3", "book.opus", "book.webm"] {
        let codec = if file.ends_with("m4b") { "-c:a aac -f mp4" } else { "" };
        let path = folder.make(&format!("{TONE} -i book.txt -map_metadata 1 {codec} {file}").replace("  ", " "));
        let info = same_as_today(&path, 0.06);
        assert_eq!(info.chapters.len(), 3, "{file}");
        let songs = songs(&info, &About { id: "local:x", file_name: file, artwork: "covers/x.jpg", added: 5.0, book: false });
        let second = &songs[1];
        assert_eq!((songs.len(), second.id.as_str(), second.title.as_str(), second.album.as_str()), (3, "local:x:chapter:1", "日本", "The Long Way"));
        assert_eq!((second.track_number, second.start_time, second.end_time, second.duration), (2.0, 2.0, 4.25, 2.25));
        assert_eq!((second.book, second.kind, second.artist.as_str(), second.description.as_str()), (true, Kind::Local, "An Author", "About a road."));
        assert_eq!((second.artwork.as_str(), second.added), ("covers/x.jpg", 5.0));
    }
}

#[test]
fn a_song_with_chapters_stays_one_song() {
    let folder = Folder::new("mix");
    fs::write(folder.0.join("mix.txt"), BOOK.replace("Audiobook", "Mix")).unwrap();
    let info = same_as_today(&folder.make(&format!("{TONE} -i mix.txt -map_metadata 1 -c:a aac mix.m4a")), 0.06);
    let about = About { id: "local:x", file_name: "mix.m4a", ..About::default() };
    assert_eq!(songs(&info, &about).len(), 1);
    assert_eq!(songs(&info, &About { book: true, ..about }).len(), 3);
}

/// An MP3 file with an ID3 tag of version 2.3, made of these frames
fn tagged(folder: &Folder, file: &str, frames: &[(&str, &str)]) -> PathBuf {
    let path = folder.make(&format!("{TONE} -map_metadata -1 -id3v2_version 0 {file}"));
    let frames: Vec<u8> = frames.iter().flat_map(|(name, text)| [name.as_bytes(), &(text.len() as u32 + 1).to_be_bytes(), &[0, 0, 0], text.as_bytes()].concat()).collect();
    let size = [21, 14, 7, 0].map(|shift| (frames.len() >> shift) as u8 & 127);
    fs::write(&path, [b"ID3\x03\0\0", &size[..], &frames, &fs::read(&path).unwrap()].concat()).unwrap();
    path
}

#[test]
fn old_tags_do_not_cut_off_the_new_ones() {
    let folder = Folder::new("old");
    let long = "Concerto-for-Two-Violins-in-D-minor,-BWV-1043-日本";
    let info = same_as_today(&folder.make(&format!("{TONE} -metadata title={long} -metadata album=Début -write_id3v1 1 both.mp3")), 0.06);
    assert_eq!(info.title, long);
    // Only old tags: title, artist, album and year, in 128 bytes at the end
    let path = tagged(&folder, "old.mp3", &[]);
    let old = [&b"TAGShort"[..], &[0; 85], b"1993", &[0; 31]].concat();
    fs::write(&path, [fs::read(&path).unwrap(), old].concat()).unwrap();
    let info = same_as_today(&path, 0.06);
    assert_eq!((info.title.as_str(), info.year), ("Short", 1993));
}

#[test]
fn a_day_is_no_year_and_numbers_from_itunes_are_no_description() {
    let folder = Folder::new("itunes");
    let path = tagged(&folder, "itunes.mp3", &[("TDAT", "0507"), ("COMM", "engiTunNORM\0 00000A2B 00000B1C"), ("TYER", "1993")]);
    let info = ours(&path);
    assert_eq!((info.year, info.description.as_str()), (1993, ""));
}

#[test]
fn pictures_of_chapters_are_no_titles() {
    let folder = Folder::new("pictures");
    fs::write(folder.0.join("book.txt"), BOOK).unwrap();
    let path = folder.make(&format!("{TONE} -i book.txt -map_metadata 1 -c:a aac -f mp4 book.m4b"));
    let mut bytes = fs::read(&path).unwrap();
    let mut change = |from: &[u8], to: &[u8]| {
        let at = bytes.windows(from.len()).position(|part| part == from).unwrap();
        bytes[at..at + to.len()].copy_from_slice(to);
    };
    // Without the second list, and with a track that says it holds pictures
    change(b"chpl", b"none");
    change(b"hdlr\0\0\0\0\0\0\0\0text", b"hdlr\0\0\0\0\0\0\0\0vide");
    fs::write(&path, bytes).unwrap();
    assert_eq!(ours(&path).chapters, []);
}

#[test]
fn a_file_without_tags_gets_its_own_name() {
    let folder = Folder::new("bare");
    let info = ours(&folder.make(&format!("{TONE} -map_metadata -1 bare.wav")));
    let songs = songs(&info, &About { id: "local:x", file_name: "Side A. Live.wav", ..About::default() });
    assert_eq!((songs[0].title.as_str(), songs[0].artist.as_str(), songs[0].format.as_str(), songs[0].book), ("Side A. Live", "Unknown artist", "WAV", false));
}

#[test]
fn importing_copies_the_file_and_its_cover() {
    let folder = Folder::new("import");
    folder.make("-f lavfi -i color=red:size=64x64 -frames:v 1 cover.png");
    folder.make("-f lavfi -i color=red:size=64x64 -frames:v 1 cover.jpg");
    let (audio, covers) = (folder.0.join("audio"), folder.0.join("covers"));
    for (picture, file) in [("cover.png", "song.mp3"), ("cover.jpg", "song.m4a"), ("cover.jpg", "song.flac")] {
        let path = folder.make(&format!("{TONE} -i {picture} -map 0 -map 1 -c:v copy -disposition:v attached_pic {file}"));
        let imported = import(File::open(&path).unwrap(), file, false, &audio, &covers, "covers/").unwrap();
        let song = &imported.songs[0];
        let place = &imported.files[&song.id];
        assert_eq!(fs::read(place).unwrap(), fs::read(&path).unwrap(), "{file}");
        assert!(Path::new(place).starts_with(&audio));
        let cover = song.artwork.strip_prefix("covers/").unwrap_or_else(|| panic!("{file} has no cover"));
        assert_eq!(fs::read(covers.join(cover)).unwrap(), fs::read(folder.0.join(picture)).unwrap(), "cover of {file}");
        assert_eq!(cover.rsplit_once('.').unwrap().1, picture.rsplit_once('.').unwrap().1);
        assert!(song.added > 1.7e12);
    }
}

#[test]
fn a_file_that_fails_leaves_nothing_behind() {
    let folder = Folder::new("broken");
    let (audio, covers) = (folder.0.join("audio"), folder.0.join("covers"));
    let error = import(&b"this is no sound"[..], "Broken.mp3", false, &audio, &covers, "").unwrap_err();
    assert!(error.starts_with("Cannot open Broken.mp3"), "{error}");
    assert!(import(&b"text"[..], "notes.txt", false, &audio, &covers, "").is_err());
    assert_eq!(fs::read_dir(&audio).unwrap().count() + fs::read_dir(&covers).unwrap().count(), 0);
}

#[test]
fn a_folder_is_searched_through() {
    let folder = Folder::new("walk");
    fs::create_dir_all(folder.0.join("b/c")).unwrap();
    for file in ["b/c/2.OPUS", "b/1.mp3", "a.flac", "b/cover.jpg", "notes"] {
        fs::write(folder.0.join(file), "").unwrap();
    }
    std::os::unix::fs::symlink(&folder.0, folder.0.join("b/round")).unwrap();
    let found = timbre_files::audio_files(&folder.0).unwrap();
    let names: Vec<_> = found.iter().map(|path| path.strip_prefix(&folder.0).unwrap().to_str().unwrap()).collect();
    assert_eq!(names, ["a.flac", "b/1.mp3", "b/c/2.OPUS"]);
}

#[test]
fn space_counts_each_file_once_and_no_books() {
    let folder = Folder::new("usage");
    let path = folder.0.join("one.mp3");
    fs::write(&path, [0; 100]).unwrap();
    let song = |id: &str, book| Song { id: id.into(), kind: Kind::Local, book, ..Song::default() };
    let songs = [song("a", false), song("b", false), song("book", true), song("gone", false), song("android", false), song("secret", false)];
    let place = path.to_str().unwrap();
    let places = [("a", place), ("b", place), ("book", place), ("gone", "/nowhere/x.mp3"), ("android", "content://a"), ("secret", "content://b")];
    let files = places.map(|(id, place)| (id.to_owned(), place.to_owned())).into();
    let usage = usage(&songs, &files, |address| (address == "content://a").then_some(50));
    assert_eq!((usage.bytes, usage.tracks, usage.unknown), (150, 3, 1));
}
