//! Exports songs and has FFmpeg, ffprobe and Python look at what came out.

mod tools;

use std::fs::{self, File};
use std::path::Path;
use std::process::Command;
use std::sync::atomic::AtomicBool;
use timbre_convert::{convert, file_name, Format, Library, CANCELLED};
use timbre_library::Song;
use tools::*;

static GO: AtomicBool = AtomicBool::new(false);

fn song() -> Song {
    Song { id: "local:1".into(), title: "Älteres Lied".into(), artist: "Björk / Ä".into(), album: "An album".into(), year: 1998.0, track_number: 7.0, ..Song::default() }
}

fn probe(folder: &Folder, file: &str) -> String {
    let run = Command::new("ffprobe").current_dir(&folder.0).args(["-loglevel", "warning", "-show_format", "-show_streams", "-of", "default=nw=1", file]).output().unwrap();
    assert!(run.stderr.is_empty(), "{file}: {}", String::from_utf8_lossy(&run.stderr));
    String::from_utf8(run.stdout).unwrap()
}

/// How alike two sounds are if neither is moved: 1 is the same
fn alike(one: &[f32], other: &[f32]) -> f64 {
    let sum = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(a, b)| *a as f64 * *b as f64).sum::<f64>();
    sum(one, other) / (sum(one, one) * sum(other, other)).sqrt()
}

/// Exports a file and compares it with the same sound, turned into this rate by FFmpeg
fn check(name: &str, source: &str, format: Format, rate: u32, channels: usize) {
    let folder = Folder::new(name);
    // Deep noise, which no encoder leaves out
    let make = |more: &str, file: &str| folder.ffmpeg(&format!("-f lavfi -i anoisesrc=color=brown:seed=7:amplitude=0.4:sample_rate=48000:duration=7.3 {more} {file}"));
    make(&format!("-af lowpass=3000 {source}"), "in.wav");
    let (codec, ending) = if format == Format::Mp3 { ("mp3", "mp3") } else { ("opus", "opus") };
    let out = format!("out.{ending}");
    convert(&song(), &folder.0.join("in.wav"), format, &folder.0.join(&out), &GO).unwrap();

    let facts = probe(&folder, &out);
    let tags = ["title=Älteres Lied", "artist=Björk / Ä", "album=An album", "date=1998", "track=7"];
    for fact in [format!("codec_name={codec}"), format!("sample_rate={rate}"), format!("channels={channels}")].iter().map(String::as_str).chain(tags) {
        assert!(facts.lines().any(|line| line.trim_start_matches("TAG:").eq_ignore_ascii_case(fact)), "{name}: no {fact} in {facts}");
    }
    let bits: f64 = facts.lines().rev().find_map(|line| line.strip_prefix("bit_rate=")?.parse().ok()).unwrap();
    let expected = if format == Format::Mp3 { 319_000.0..325_000.0 } else { 80_000.0..170_000.0 };
    assert!(expected.contains(&bits), "{name}: {bits} bits per second");

    let ours = folder.decoded(&out);
    folder.ffmpeg(&format!("-i in.wav -ar {rate} right.wav"));
    let right = folder.decoded("right.wav");
    // A gapless player hears exactly the song, no silence around it
    assert!(ours.len().abs_diff(right.len()) <= 1, "{name}: {} frames, not {}", ours.len(), right.len());
    // FFmpeg's own Opus files get 0.99 here, because Opus leaves out the very deepest tones
    let enough = if format == Format::Mp3 { 0.999 } else { 0.99 };
    let here = alike(&ours[1..], &right[1..]);
    assert!(here > enough, "{name}: {here}");
    // Not even one frame early or late
    assert!(here > alike(&ours[1..], &right) && here > alike(&ours, &right[1..]), "{name}: moved");
}

macro_rules! check {
    ($($name:ident $source:literal $format:ident $rate:literal $channels:literal)*) => { $(#[test] fn $name() { check(stringify!($name), $source, Format::$format, $rate, $channels); })* };
}
check! {
    mp3_from_a_cd "-ar 44100 -ac 2" Mp3 44100 2
    mp3_at_48 "-ar 48000 -ac 2" Mp3 48000 2
    mp3_in_mono "-ar 32000 -ac 1" Mp3 32000 1
    mp3_from_half_a_cd "-ar 22050 -ac 2" Mp3 44100 2
    mp3_from_96 "-ar 96000 -ac 2" Mp3 48000 2
    opus_from_a_cd "-ar 44100 -ac 2" Opus 48000 2
    opus_in_mono "-ar 48000 -ac 1" Opus 48000 1
    opus_from_96 "-ar 96000 -ac 2" Opus 48000 2
}

#[test]
fn a_chapter_is_cut_out_exactly() {
    let folder = Folder::new("chapter");
    let book = folder.noise(12.0, "-ac 1 -c:a aac -b:a 128k", "book.m4b");
    let chapter = Song { start_time: 3.5, end_time: 8.0, ..song() };
    convert(&chapter, &book, Format::Opus, &folder.0.join("chapter.opus"), &GO).unwrap();
    folder.ffmpeg("-i book.m4b -ss 3.5 -t 4.5 -ar 48000 right.wav");
    let (ours, right) = (folder.decoded("chapter.opus"), folder.decoded("right.wav"));
    assert_eq!(ours.len(), 216_000);
    let alike = alike(&ours, &right);
    assert!(alike > 0.9, "{alike}");
}

#[test]
fn very_short_and_very_loud() {
    let folder = Folder::new("short");
    folder.ffmpeg("-f lavfi -i sine=duration=0.001:sample_rate=44100 short.wav");
    folder.ffmpeg("-f lavfi -i anoisesrc=duration=1:amplitude=1 -af volume=6 -c:a pcm_f32le loud.wav");
    for file in ["short.wav", "loud.wav"] {
        for (format, out) in [(Format::Mp3, "out.mp3"), (Format::Opus, "out.opus")] {
            convert(&song(), &folder.0.join(file), format, &folder.0.join(out), &GO).unwrap();
            assert!(!folder.decoded(out).is_empty());
        }
    }
}

#[test]
fn what_fails_leaves_nothing_behind() {
    let folder = Folder::new("fails");
    fs::write(folder.0.join("text.mp3"), "This is no music.").unwrap();
    let path = folder.noise(1.0, "", "good.wav");
    let out = folder.0.join("out.opus");
    let fails = |file: &Path, song: &Song, cancel: bool| {
        let why = convert(song, file, Format::Opus, &out, &AtomicBool::new(cancel)).unwrap_err();
        assert!(!out.exists());
        why
    };
    assert!(fails(&folder.0.join("text.mp3"), &song(), false).starts_with("Cannot convert Älteres Lied: Cannot open text.mp3"));
    assert!(fails(&folder.0.join("missing.mp3"), &song(), false).starts_with("Cannot convert Älteres Lied: "));
    assert_eq!(fails(&path, &Song { start_time: 5.0, ..song() }, false), "Cannot convert Älteres Lied: there is no sound in it");
    assert_eq!(fails(&path, &song(), true), CANCELLED);
}

/// Names and sizes in a ZIP file, as Python reads them after checking every sum
fn listed(file: &Path) -> String {
    let script = "import sys,zipfile\nz=zipfile.ZipFile(sys.argv[1])\nassert z.testzip() is None\nfor i in z.infolist(): print(i.filename, i.file_size)";
    let run = Command::new("python3").env("PYTHONIOENCODING", "utf-8").args(["-I", "-c", script]).arg(file).output().unwrap();
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let test = Command::new("unzip").arg("-tq").arg(file).output().unwrap();
    assert!(test.status.success(), "{}", String::from_utf8_lossy(&test.stdout));
    String::from_utf8(run.stdout).unwrap()
}

#[test]
fn a_library_in_a_zip() {
    let folder = Folder::new("zip");
    let one = folder.noise(1.0, "-c:a flac", "one.flac");
    let cached = folder.noise(1.0, "-c:a libopus", "cached.webm");
    let two = folder.0.join("dQw4w9WgXcQ.audio");
    fs::rename(cached, &two).unwrap();
    let chapters = [1.0, 2.0].map(|n| Song { title: format!("Chapter {n}"), track_number: n, start_time: (n - 1.0) * 0.5, end_time: n * 0.5, ..song() });
    let songs = [(song(), &two), (chapters[0].clone(), &one), (chapters[1].clone(), &one)];
    assert_eq!(file_name(&songs[0].0, &two, Format::Original).unwrap(), "Älteres Lied.webm");
    assert_eq!(file_name(&songs[0].0, &two, Format::Mp3).unwrap(), "Älteres Lied.mp3");

    let stage = folder.0.join("stage");
    fs::create_dir(&stage).unwrap();
    let export = |format, file: &str| {
        let file = folder.0.join(file);
        let mut library = Library::new(File::create(&file).unwrap(), format, &stage, &GO);
        let counts: Vec<usize> = songs.iter().map(|(song, file)| library.add(song, file).unwrap()).collect();
        library.finish().unwrap();
        assert_eq!(fs::read_dir(&stage).unwrap().count(), 0, "something was left behind");
        (counts, listed(&file))
    };
    let size = |file: &Path| fs::metadata(file).unwrap().len();
    // Both chapters are in one file
    let expected = format!("1-Björk _ Ä-Älteres Lied.webm {}\n2-Björk _ Ä-Chapter 1.flac {}\n", size(&two), size(&one));
    assert_eq!(export(Format::Original, "original.zip"), (vec![1, 2, 2], expected));
    let (counts, names) = export(Format::Mp3, "mp3.zip");
    assert_eq!(counts, [1, 2, 3]);
    let names: Vec<&str> = names.lines().map(|line| line.rsplit_once(' ').unwrap().0).collect();
    assert_eq!(names, ["1-Björk _ Ä-Älteres Lied.mp3", "2-Björk _ Ä-Chapter 1.mp3", "3-Björk _ Ä-Chapter 2.mp3"]);
}

#[test]
fn a_cancelled_library() {
    let folder = Folder::new("cancelled");
    let file = folder.noise(1.0, "", "one.wav");
    let cancel = AtomicBool::new(false);
    let mut library = Library::new(Vec::new(), Format::Original, &folder.0, &cancel);
    library.add(&song(), &file).unwrap();
    cancel.store(true, std::sync::atomic::Ordering::Relaxed);
    assert_eq!(library.add(&song(), &file).unwrap_err(), CANCELLED);
    assert_eq!(library.finish().unwrap_err(), CANCELLED);
}

/// Needs 5 GB of space: `cargo test --release -- --ignored`
#[test]
#[ignore]
fn a_library_of_more_than_4_gb() {
    let folder = Folder::new("large");
    let small = folder.noise(1.0, "", "small.wav");
    let large = folder.0.join("large.wav");
    // Mostly a hole, which takes no space here, but does in the ZIP file
    File::create(&large).unwrap().set_len((1 << 32) + 5).unwrap();
    let zip = folder.0.join("large.zip");
    let mut library = Library::new(File::create(&zip).unwrap(), Format::Original, &folder.0, &GO);
    library.add(&song(), &small).unwrap();
    library.add(&song(), &large).unwrap();
    library.add(&song(), &small.with_file_name("small.wav")).unwrap();
    let last = folder.noise(2.0, "", "last.wav");
    library.add(&song(), &last).unwrap();
    library.finish().unwrap();
    let names = listed(&zip);
    assert_eq!(names.lines().count(), 3);
    assert!(names.contains(&format!("{}", (1u64 << 32) + 5)));
}
