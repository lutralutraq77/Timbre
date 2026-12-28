//! The songs are made with FFmpeg, and read back with it too: another program than the one that wrote them

use super::*;
use std::path::PathBuf;
use std::process::Command;

fn ffmpeg(arguments: &[&str]) -> String {
    let done = Command::new("ffmpeg").args(["-hide_banner", "-loglevel", "error", "-y"]).args(arguments).output().expect("these tests need FFmpeg");
    assert!(done.status.success(), "{arguments:?}: {}", String::from_utf8_lossy(&done.stderr));
    String::from_utf8_lossy(&done.stdout).into_owned()
}

/// What FFmpeg finds in the file, and a sum of its sound
fn look(path: &Path) -> (String, String) {
    let path = path.to_str().unwrap();
    let tags = Command::new("ffprobe").args(["-v", "error", "-show_entries", "format_tags:stream_tags", path]).output().unwrap();
    (String::from_utf8_lossy(&tags.stdout).to_lowercase(), ffmpeg(&["-i", path, "-map", "0:a", "-f", "md5", "-"]))
}

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("timbre-tags-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

fn some() -> Tags {
    Tags { title: "Größer – 大きい".into(), artist: "Ada".into(), album: "First".into(), year: 1999, track: 3, album_artist: "Various".into(), disc: 2, isrc: "GBAYE0601498".into() }
}

#[test]
fn every_kind_of_file_gets_its_tags_and_keeps_its_sound() {
    let folder = folder("kinds");
    let cover = folder.join("cover.png");
    ffmpeg(&["-f", "lavfi", "-i", "color=red:s=40x40", "-frames:v", "1", cover.to_str().unwrap()]);
    let kinds: [(&str, &[&str], bool); 9] = [
        ("v3.mp3", &["-id3v2_version", "3", "-write_id3v1", "1"], true), ("v4.mp3", &["-id3v2_version", "4"], true), ("a.flac", &[], true),
        ("a.ogg", &["-c:a", "libvorbis"], false), ("a.opus", &["-c:a", "libopus"], false), ("a.wav", &[], false),
        ("end.m4a", &["-c:a", "aac"], true), ("front.m4a", &["-c:a", "aac", "-movflags", "+faststart"], true), ("pieces.m4a", &["-c:a", "aac", "-movflags", "+frag_keyframe+empty_moov+default_base_moof", "-frag_duration", "500000"], false),
    ];
    for (name, how, pictured) in kinds {
        let (from, to) = (folder.join(name), folder.join(format!("new-{name}")));
        let mut make = vec!["-f", "lavfi", "-i", "sine=440:duration=3"];
        if pictured {
            make.extend(["-i", cover.to_str().unwrap(), "-map", "0", "-map", "1", "-c:v", "copy", "-disposition:v", "attached_pic"]);
        }
        make.extend(["-metadata", "title=Old", "-metadata", "artist=Someone", "-metadata", "genre=Jazz", "-metadata", "comment=Kept", "-metadata", "track=1/12"]);
        make.extend(how);
        make.push(from.to_str().unwrap());
        ffmpeg(&make);

        write_tags(&from, &to, &some()).unwrap_or_else(|why| panic!("{name}: {why}"));
        let info = read(File::open(&to).unwrap(), name).unwrap();
        assert_eq!((info.title.as_str(), info.artist.as_str(), info.album.as_str(), info.year, info.track), ("Größer – 大きい", "Ada", "First", 1999, 3), "{name}");
        assert_eq!(info.cover, read(File::open(&from).unwrap(), name).unwrap().cover, "{name}");
        assert_eq!(info.cover.is_some(), pictured, "{name}");
        let (text, sound) = look(&to);
        assert_eq!(sound, look(&from).1, "{name}");
        let mut lines = vec!["title=größer – 大きい", "artist=ada", "album=first", "genre=jazz"];
        if name != "a.wav" {
            lines.extend(["album_artist=various", "disc=2"]);
        }
        for line in lines {
            assert!(text.contains(line), "{name} has no {line}: {text}");
        }
        assert!(text.contains("comment=kept") || text.contains("description=kept"), "{name}: {text}");
        assert!(!text.contains("someone") && !text.contains("=old"), "{name}: {text}");

        // Taking fields away, and once more over the first change
        let again = folder.join(format!("again-{name}"));
        write_tags(&to, &again, &Tags { title: "Only".into(), ..Tags::default() }).unwrap_or_else(|why| panic!("{name}: {why}"));
        let info = read(File::open(&again).unwrap(), name).unwrap();
        assert_eq!((info.title.as_str(), info.artist.as_str(), info.album.as_str(), info.year, info.track), ("Only", "", "", 0, 0), "{name}");
        assert_eq!(look(&again).1, sound, "{name}");
    }
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_file_without_any_tags_and_one_with_long_ones() {
    let folder = folder("none");
    for name in ["a.mp3", "a.flac", "a.opus", "a.ogg", "a.m4a", "a.wav"] {
        let (from, to) = (folder.join(name), folder.join(format!("new-{name}")));
        let source = folder.join(format!("source-{name}"));
        let mut make = vec!["-f", "lavfi", "-i", "sine=440:duration=2"];
        if name == "a.ogg" {
            make.extend(["-c:a", "libvorbis"]);
        }
        make.push(source.to_str().unwrap());
        ffmpeg(&make);
        let mut strip = vec!["-i", source.to_str().unwrap(), "-c", "copy", "-map_metadata", "-1", "-bitexact"];
        if name == "a.mp3" {
            strip.extend(["-id3v2_version", "0"]);
        }
        strip.push(from.to_str().unwrap());
        ffmpeg(&strip);
        // In an Ogg file this takes several pages
        let tags = Tags { title: "T".into(), album: "long ".repeat(30_000).trim_end().into(), ..Tags::default() };
        write_tags(&from, &to, &tags).unwrap_or_else(|why| panic!("{name}: {why}"));
        assert_eq!(look(&from).1, look(&to).1, "{name}");
    }
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_damaged_file_is_refused() {
    let folder = folder("damaged");
    let path = folder.join("a.flac");
    ffmpeg(&["-f", "lavfi", "-i", "sine=440:duration=1", path.to_str().unwrap()]);
    let bytes = std::fs::read(&path).unwrap();
    for name in ["a.mp3", "a.flac", "a.opus", "a.m4a", "a.wav"] {
        for cut in [0, 3, 30, 60] {
            std::fs::write(folder.join(name), &bytes[..cut]).unwrap();
            assert!(write_tags(&folder.join(name), &folder.join("new"), &some()).is_err(), "{name} {cut}");
        }
    }
    std::fs::remove_dir_all(folder).unwrap();
}

/// A tag of version 4 with a title, a picture and a comment, whose sizes and beginning are up to the test
fn tag(size: fn(usize) -> [u8; 4], flags: u8, picture: &[u8]) -> Vec<u8> {
    let mut frames = Vec::new();
    for (id, body) in [(b"TIT2", &b"\0Old"[..]), (b"APIC", picture), (b"COMM", &b"\0eng\0Kept"[..])] {
        frames.extend(id);
        frames.extend(size(body.len()));
        frames.extend([0, 0]);
        frames.extend(body);
    }
    frames.extend([0; 50]);
    let mut all = b"ID3\x04\0".to_vec();
    all.push(flags);
    all.extend(safe_size(frames.len()));
    all.extend(frames);
    all
}
fn safe_size(size: usize) -> [u8; 4] {
    [0, (size >> 14) as u8 & 127, (size >> 7) as u8 & 127, size as u8 & 127]
}

#[test]
fn tags_of_other_programs_keep_their_picture_and_what_comes_after_it() {
    // Zeros where the wrong size ends look like the room after the last frame
    let picture: Vec<u8> = b"\0image/png\0\x03\0".iter().copied().chain([0; 400]).collect();
    let changes = vec![(Field::Title, "New".to_string())];
    for (size, flags) in [((|size| (size as u32).to_be_bytes()) as fn(usize) -> [u8; 4], 0), (safe_size, 0), (safe_size, 0x80)] {
        let mut new = Vec::new();
        id3::write(&mut std::io::Cursor::new(tag(size, flags, &picture)), &mut new, &changes).unwrap();
        let has = |part: &[u8]| new.windows(part.len()).any(|here| here == part);
        assert!(has(b"\0New") && !has(b"\0Old"));
        assert!(has(&picture) && has(b"\0eng\0Kept"));
        // The zeros inside the frames are still announced
        assert_eq!(new[5], flags);
    }
}
