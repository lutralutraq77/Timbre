//! Checks files for damage, and makes repaired copies of songs

use crate::ffmpeg;
use crate::movein::keep_secret;
use crate::tags::{beside, Temporary};
use crate::tasks::{Working, CANCELLED};
use serde_json::{json, Map, Value};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::Mutex;
use std::time::UNIX_EPOCH;

/// Rebuilt peaks can pass full scale, so every repair ends in a limiter
const LIMITER: &str = "alimiter=level=disabled:limit=0.891";
/// Prints how far the sound is. FFmpeg 7 and 8 leave the time out of -progress when a song has a cover.
const POSITION: &str = "ametadata=mode=add:key=timbre:value=1,ametadata=mode=print:key=timbre:file=-:direct=1";

fn loudness(file: &str, start: u32, above: u32, working: &Working) -> Result<f64, String> {
    let filter = if above > 0 { format!("firequalizer=gain='if(lt(f,{above}),-90,0)',") } else { String::new() } + "astats=measure_perchannel=none";
    let start = start.to_string();
    let done = ffmpeg::run(&["-loglevel", "info", "-ss", &start, "-t", "30", "-i", file, "-map", "0:a:0", "-af", &filter, "-f", "null", "-"], &working.cancel, |_| {})?;
    let level = done.said.split_once("RMS level dB:").and_then(|(_, rest)| rest.split_whitespace().next()).ok_or("This file could not be measured.")?;
    if level.contains("inf") { Ok(-120.0) } else { level.parse().map_err(|_| "This file could not be measured.".into()) }
}

/// Where the high sounds end, if a lossy encoder cut them off: in one steep step. Natural music fades out.
fn cutoff(file: &str, length: f64, working: &Working) -> Result<Option<u32>, String> {
    const PROBES: [u32; 7] = [11000, 13000, 14000, 15000, 16000, 17000, 18000];
    let start = if length > 90.0 { (length / 3.0) as u32 } else { 0 };
    let whole = loudness(file, start, 0, working)?;
    if whole < -60.0 {
        return Ok(None);
    }
    let mut before = None;
    for probe in PROBES {
        let level = loudness(file, start, probe, working)?;
        if before.is_some_and(|before: f64| before - level >= 15.0 && level <= whole - 50.0) {
            return Ok(Some(probe));
        }
        before = Some(level);
    }
    Ok(None)
}

/// A name in this folder that no file has: "Song", or "Song 2"
pub fn free_name(folder: &Path, name: &str, ending: &str) -> PathBuf {
    (1..).map(|number| folder.join(if number > 1 { format!("{name} {number}.{ending}") } else { format!("{name}.{ending}") }))
        .find(|path| path.symlink_metadata().is_err()).unwrap_or_default()
}

/// Writes a repaired copy beside the song, which is only read itself
pub fn repair(file: &Path, kind: &str, format: &str, length: f64, working: &Working) -> Result<PathBuf, String> {
    let name = file.to_str().ok_or("The name of this file is no text.")?;
    let (ending, how): (_, &[&str]) = match format {
        "FLAC" => ("flac", &["-c:a", "flac", "-compression_level", "5"]),
        "MP3 320" => ("mp3", &["-c:a", "libmp3lame", "-b:a", "320k"]),
        _ => return Err("Choose a repair and a format.".into()),
    };
    let chain = match kind {
        "declick" => "adeclick,adeclip".to_string(),
        "denoise" => "adeclick,adeclip,afftdn=nr=12:nf=-40".into(),
        "vinyl" => "firequalizer=gain='if(lt(f,30),-60,0)',adeclick,adeclip,afftdn=nr=16:nf=-35:nt=v".into(),
        "strong" => "adeclick,adeclip,afftdn=nr=20:nf=-30".into(),
        "enhance" => {
            let cutoff = f64::from(cutoff(name, length, working)?.ok_or("This song already has its full treble, so there is nothing to add.")?);
            format!("aexciter=amount=1:drive=8.5:blend=0:freq={}:ceil={}", (cutoff * 0.55).max(4000.0) as u32, (cutoff * 1.3).min(20000.0) as u32)
        }
        _ => return Err("Choose a repair and a format.".into()),
    };
    let new = Temporary::new(beside(file, ending));
    let said = |why: std::io::Error| match why.kind() {
        std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::ReadOnlyFilesystem => "Timbre does not have permission to save beside this song.".to_string(),
        _ => format!("This song could not be repaired: {why}"),
    };
    File::create(&new.0).map_err(said)?;
    let filter = format!("{chain},{LIMITER},{POSITION}");
    let mut arguments = vec!["-loglevel", "error", "-y", "-filter_threads", "1", "-i", name, "-map", "0:a:0", "-map", "0:v:0?", "-c:v", "copy", "-disposition:v", "attached_pic", "-af", &filter];
    if ending == "flac" {
        // Lossy sound holds nothing below 16 bits, so more only takes space
        let lossless = file.extension().is_some_and(|ending| ending.eq_ignore_ascii_case("flac") || ending.eq_ignore_ascii_case("wav"));
        arguments.extend(["-sample_fmt", if lossless { "s32" } else { "s16" }]);
    }
    arguments.extend(how);
    arguments.push(new.0.to_str().unwrap_or_default());
    let done = ffmpeg::lines(&arguments, &working.cancel, |line| {
        let time = line.split_once("pts_time:").and_then(|(_, rest)| rest.split_whitespace().next()?.parse::<f64>().ok());
        if let (Some(time), true) = (time, length > 0.0) {
            working.at((time / length * 100.0).min(99.0) as usize, 100);
        }
    })?;
    if !done.good || fs::metadata(&new.0).map_or(0, |about| about.len()) == 0 {
        eprintln!("Repair failed: {}", done.said);
        return Err("This song could not be repaired.".into());
    }
    let stem = file.file_stem().unwrap_or_default().to_string_lossy();
    let place = free_name(file.parent().unwrap_or(Path::new("/")), &format!("{stem} ({})", if kind == "enhance" { "enhanced" } else { "restored" }), ending);
    fs::rename(&new.0, &place).map_err(said)?;
    Ok(place)
}

/// How exact a FLAC file is, and the sum of its sound that is written in it
fn stored(file: &Path) -> std::io::Result<Option<(u8, Option<String>)>> {
    let mut open = File::open(file)?;
    let mut head = [0; 10];
    let _ = open.read_exact(&mut head);
    // An MP3 tag in front doesn't belong there, but some have one
    let skip = if head.starts_with(b"ID3") { 10 + head[6..].iter().fold(0, |sum, byte| sum << 7 | u64::from(byte & 127)) } else { 0 };
    open.seek(SeekFrom::Start(skip))?;
    let mut info = [0; 42];
    if open.read_exact(&mut info).is_err() || !info.starts_with(b"fLaC") {
        return Ok(None);
    }
    let bits = ((info[20] & 1) << 4 | info[21] >> 4) + 1;
    let sum = &info[26..42];
    Ok(Some((bits, sum.iter().any(|byte| *byte > 0).then(|| hex(sum)))))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// What is wrong with a file, in one sentence, or nothing
fn problem(file: &Path, length: f64, working: &Working) -> Result<Option<String>, String> {
    let some = |text: &str| Ok(Some(text.to_string()));
    match fs::metadata(file) {
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => return some("The file is missing."),
        Err(_) => return some("Timbre is not allowed to read this file."),
        Ok(about) if about.len() == 0 => return some("The file is empty."),
        Ok(_) => {}
    }
    let Some(name) = file.to_str() else { return some("The file could not be checked.") };
    if file.extension().is_some_and(|ending| ending.eq_ignore_ascii_case("flac")) {
        match stored(file) {
            Err(_) => return some("Timbre is not allowed to read this file."),
            Ok(None) => return some("This is not a FLAC file."),
            Ok(Some((bits @ (8 | 16 | 24 | 32), Some(sum)))) => {
                let (codec, kind) = if bits == 8 { ("pcm_s8".into(), "s8".into()) } else { (format!("pcm_s{bits}le"), format!("s{bits}le")) };
                let mut found = gtk::glib::Checksum::new(gtk::glib::ChecksumType::Md5).ok_or("The file could not be checked.")?;
                let done = ffmpeg::run(&["-loglevel", "error", "-i", name, "-map", "0:a:0", "-c:a", &codec, "-f", &kind, "-"], &working.cancel, |piece| found.update(piece))?;
                let right = done.good && found.string().is_some_and(|found| found == sum);
                return if right { Ok(None) } else { some("The audio does not match the checksum saved in the file.") };
            }
            Ok(Some(_)) => {}
        }
    }
    let mut end = 0.0;
    let done = ffmpeg::lines(&["-loglevel", "error", "-i", name, "-map", "0:a:0", "-f", "null", "-progress", "pipe:1", "-"], &working.cancel, |line| {
        if let Some(time) = line.strip_prefix("out_time_us=").and_then(|time| time.parse::<f64>().ok()) {
            end = time / 1e6;
        }
    })?;
    if !done.good {
        return some("The audio cannot be decoded.");
    }
    // A decoder complains about small things in many files. Missing sound is another matter.
    let short = length > 0.0 && end < length - (length * 0.02).max(3.0);
    Ok(short.then(|| format!("Only {}:{:02} of the audio can be played.", end as u32 / 60, end as u32 % 60)))
}

fn sum(file: &Path, working: &Working) -> Result<String, String> {
    let cannot = |_| "The file could not be checked.".to_string();
    let mut sum = gtk::glib::Checksum::new(gtk::glib::ChecksumType::Sha256).ok_or("The file could not be checked.")?;
    let (mut open, mut piece) = (File::open(file).map_err(cannot)?, vec![0; 1 << 17]);
    loop {
        if working.cancelled() {
            return Err(CANCELLED.into());
        }
        match open.read(&mut piece).map_err(cannot)? {
            0 => return Ok(sum.string().unwrap_or_default()),
            size => sum.update(&piece[..size]),
        }
    }
}

/// A file with the id of its song, and how long that is
pub type Listed = (String, PathBuf, f64);

/// Checks files, two at a time. `history` remembers what was in them, so one that changed by itself is noticed.
pub fn check(files: &[Listed], history: &Path, working: &Working) -> Result<Value, String> {
    ffmpeg::run(&["-version"], &working.cancel, |_| {})?;
    let before: Map<String, Value> = fs::read(history).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
    let (known, problems) = (Mutex::new(before.clone()), Mutex::new(Vec::new()));
    let (next, done) = (AtomicUsize::new(0), AtomicUsize::new(0));
    std::thread::scope(|scope| {
        for _ in 0..2 {
            scope.spawn(|| loop {
                let at = next.fetch_add(1, SeqCst);
                let Some((id, file, length)) = files.get(at).filter(|_| !working.cancelled()) else { break };
                let look = || -> Result<Option<String>, String> {
                    if let Some(problem) = problem(file, *length, working)? {
                        return Ok(Some(problem));
                    }
                    let about = fs::metadata(file).map_err(|_| "The file could not be checked.")?;
                    let changed = about.modified().ok().and_then(|time| time.duration_since(UNIX_EPOCH).ok()).unwrap_or_default().as_millis();
                    let (key, sum) = (format!("{}:{changed}", about.len()), sum(file, working)?);
                    let name = file.to_string_lossy().into_owned();
                    if before.get(&name).is_some_and(|old| old["key"] == key && old["sum"] != sum) {
                        return Ok(Some("The contents changed although nothing saved the file. The disk may be failing.".into()));
                    }
                    known.lock().unwrap().insert(name, json!({ "key": key, "sum": sum }));
                    Ok(None)
                };
                match look() {
                    _ if working.cancelled() => break,
                    Ok(None) => {}
                    Ok(Some(problem)) | Err(problem) => problems.lock().unwrap().push((at, json!({ "id": id, "problem": problem }))),
                }
                working.at(done.fetch_add(1, SeqCst) + 1, files.len());
            });
        }
    });
    let mut known = known.into_inner().unwrap();
    known.retain(|name, _| files.iter().any(|(_, file, _)| file.to_str() == Some(name)));
    if let Err(why) = keep_secret(history, &Value::from(known).to_string()) {
        eprintln!("Could not save the file checks: {why}");
    }
    if working.cancelled() {
        return Err(CANCELLED.into());
    }
    let mut problems = problems.into_inner().unwrap();
    problems.sort_by_key(|(at, _)| *at);
    Ok(json!({ "checked": files.len(), "problems": problems.into_iter().map(|(_, problem)| problem).collect::<Vec<_>>() }))
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::tasks::Tasks;
    use std::sync::atomic::AtomicBool;

    pub fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("timbre-care-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    pub fn make(arguments: &[&str]) {
        let done = ffmpeg::run(&[&["-loglevel", "error", "-y"], arguments].concat(), &AtomicBool::new(false), |_| {}).unwrap();
        assert!(done.good, "{arguments:?}: {}", done.said);
    }

    /// Changing chords over noise: enough to tell one "song" from another
    pub fn song(file: &Path, seed: u64, length: usize) {
        const RATE: usize = 44100;
        let mut state = seed;
        let mut random = move || {
            state = (state * 1_103_515_245 + 12345) & 0x7fff_ffff;
            state as f64 / 2_147_483_647.0
        };
        let mut bytes = b"RIFF".to_vec();
        let size = (length * RATE * 2) as u32;
        bytes.extend((size + 36).to_le_bytes());
        bytes.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0\x44\xac\0\0\x88\x58\x01\0\x02\0\x10\0data");
        bytes.extend(size.to_le_bytes());
        let mut notes = [0.0; 5];
        for at in 0..length * RATE {
            if at % (RATE / 5) == 0 {
                notes = notes.map(|_| 200.0 + random() * 1900.0);
            }
            let sound: f64 = notes.iter().map(|note| 3500.0 * (2.0 * std::f64::consts::PI * note * at as f64 / RATE as f64).sin()).sum();
            bytes.extend(((sound + (random() - 0.5) * 3000.0) as i16).to_le_bytes());
        }
        fs::write(file, bytes).unwrap();
    }

    #[test]
    fn a_repair_writes_a_new_file_with_the_cover_and_leaves_the_song_alone() {
        let folder = folder("repair");
        let at = |name: &str| folder.join(name).to_str().unwrap().to_string();
        song(&folder.join("x.wav"), 3, 10);
        make(&["-f", "lavfi", "-i", "color=red:s=64x64", "-frames:v", "1", &at("c.jpg")]);
        make(&["-i", &at("x.wav"), "-i", &at("c.jpg"), "-map", "0", "-map", "1", "-c:a", "libmp3lame", "-disposition:v", "attached_pic", "-metadata", "title=Song", &at("Song.mp3")]);
        let (file, before, tasks) = (folder.join("Song.mp3"), fs::read(folder.join("Song.mp3")).unwrap(), Tasks::default());
        let working = tasks.begin("Repairing").unwrap();
        for (kind, format, name) in [("declick", "FLAC", "Song (restored).flac"), ("denoise", "FLAC", "Song (restored) 2.flac"), ("vinyl", "FLAC", "Song (restored) 3.flac"), ("strong", "MP3 320", "Song (restored).mp3")] {
            assert_eq!(repair(&file, kind, format, 10.0, &working), Ok(folder.join(name)));
            let info = timbre_files::read(File::open(folder.join(name)).unwrap(), name).unwrap();
            assert!((info.seconds - 10.0).abs() < 0.2 && info.cover.is_some() && info.title == "Song", "{name}: {info:?}");
        }
        assert!(tasks.text().as_str().unwrap().contains('%'));
        assert_eq!(fs::read(&file).unwrap(), before);
        assert!(repair(&file, "other", "FLAC", 10.0, &working).unwrap_err().starts_with("Choose"));
        working.cancel.store(true, SeqCst);
        assert_eq!(repair(&file, "strong", "FLAC", 10.0, &working), Err(CANCELLED.into()));
        assert!(!fs::read_dir(&folder).unwrap().flatten().any(|entry| entry.file_name().to_string_lossy().starts_with('.')));
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn treble_is_only_added_to_songs_that_lost_it() {
        let folder = folder("treble");
        let at = |name: &str| folder.join(name).to_str().unwrap().to_string();
        make(&["-f", "lavfi", "-i", "anoisesrc=d=10:c=pink:a=0.5", &at("full.flac")]);
        make(&["-i", &at("full.flac"), "-c:a", "libmp3lame", "-b:a", "64k", &at("cut.mp3")]);
        let tasks = Tasks::default();
        let working = tasks.begin("Repairing").unwrap();
        assert!(repair(&folder.join("full.flac"), "enhance", "FLAC", 10.0, &working).unwrap_err().contains("already has its full treble"));
        assert_eq!(repair(&folder.join("cut.mp3"), "enhance", "FLAC", 10.0, &working), Ok(folder.join("cut (enhanced).flac")));
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn damage_is_reported_and_healthy_files_are_not() {
        let folder = folder("damage");
        let at = |name: &str| folder.join(name).to_str().unwrap().to_string();
        song(&folder.join("ok.wav"), 4, 12);
        let kinds: [(&str, &[&str]); 7] = [("ok.flac", &[]), ("ok24.flac", &["-sample_fmt", "s32"]), ("ok.mp3", &["-c:a", "libmp3lame"]), ("ok.m4a", &["-c:a", "aac"]), ("ok.opus", &["-c:a", "libopus"]), ("ok.ogg", &["-c:a", "libvorbis"]), ("ok.webm", &["-c:a", "libopus"])];
        for (name, how) in kinds {
            make(&[&["-i", &at("ok.wav")], how, &[&at(name)]].concat());
        }
        let mut flac = fs::read(folder.join("ok.flac")).unwrap();
        let half = flac.len() / 2;
        flac[half..half + 300].fill(0x55);
        fs::write(folder.join("bad.flac"), flac).unwrap();
        let mp3 = fs::read(folder.join("ok.mp3")).unwrap();
        fs::write(folder.join("cut.mp3"), &mp3[..mp3.len() / 2]).unwrap();
        fs::write(folder.join("fake.flac"), "nope").unwrap();
        fs::write(folder.join("empty.mp3"), "").unwrap();
        let names = ["ok.wav", "ok.flac", "ok24.flac", "ok.mp3", "ok.m4a", "ok.opus", "ok.ogg", "ok.webm", "bad.flac", "cut.mp3", "fake.flac", "empty.mp3", "gone.mp3"];
        let files: Vec<Listed> = names.map(|name| (name.to_string(), folder.join(name), 12.0)).to_vec();
        let tasks = Tasks::default();
        let look = |files: &[Listed]| check(files, &folder.join("history.json"), &tasks.begin("Checking").unwrap()).unwrap();
        let found = look(&files);
        let found: Vec<String> = found["problems"].as_array().unwrap().iter().map(|problem| format!("{} {}", problem["id"].as_str().unwrap(), problem["problem"].as_str().unwrap())).collect();
        let expected = ["bad.flac The audio does not match the checksum", "cut.mp3 Only 0:0", "fake.flac This is not a FLAC file.", "empty.mp3 The file is empty.", "gone.mp3 The file is missing."];
        assert_eq!(found.len(), expected.len(), "{found:?}");
        assert!(found.iter().zip(expected).all(|(found, start)| found.starts_with(start)), "{found:?}");

        // One bit changes, but not the date
        let wav = folder.join("ok.wav");
        let date = fs::metadata(&wav).unwrap().modified().unwrap();
        let mut bytes = fs::read(&wav).unwrap();
        bytes[5000] ^= 1;
        fs::write(&wav, bytes).unwrap();
        File::options().write(true).open(&wav).unwrap().set_modified(date).unwrap();
        assert!(look(&files[..1])["problems"][0]["problem"].as_str().unwrap().contains("disk may be failing"));
        File::options().write(true).open(&wav).unwrap().set_modified(date + std::time::Duration::from_secs(9)).unwrap();
        assert_eq!(look(&files[..1])["problems"], json!([]));
        fs::remove_dir_all(folder).unwrap();
    }
}
