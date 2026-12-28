//! Compares the sound with what FFmpeg makes of the same files. Needs `ffmpeg`.

mod tools;

use timbre_convert::Sound;
use tools::*;

/// Where `part` lies in `whole`, near `expected`, and how alike they are there: 1 is the same
fn place(part: &[f32], whole: &[f32], expected: i64) -> (i64, f64) {
    let part = &part[..part.len().min(4000)];
    let mut best = (0, -1.0);
    for lag in -1500..=1500 {
        let start = expected + lag;
        if start < 0 || start as usize + part.len() > whole.len() {
            continue;
        }
        let there = &whole[start as usize..start as usize + part.len()];
        let (mut both, mut one, mut other) = (0.0, 0.0, 0.0);
        for (a, b) in part.iter().zip(there) {
            both += (a * b) as f64;
            one += (a * a) as f64;
            other += (b * b) as f64;
        }
        let alike = both / (one * other).sqrt().max(1e-9);
        if alike > best.1 {
            best = (lag, alike);
        }
    }
    best
}

fn left(sound: &mut Sound, most: usize) -> Vec<f32> {
    let mut all = Vec::new();
    while let Some(frames) = sound.read().unwrap() {
        assert!(!frames.is_empty());
        all.extend(frames.iter().map(|frame| frame[0]));
        if all.len() >= most {
            break;
        }
    }
    all
}

/// Every frame has to be where FFmpeg has it, from the start and after each jump
fn compare(file: &str) {
    let codec = FILES.iter().find(|(_, name)| *name == file).unwrap().0;
    let folder = Folder::new(file);
    let path = folder.noise(23.0, codec, file);
    let theirs = folder.decoded(file);
    let mut sound = open(&path);
    let rate = sound.rate() as f64;

    let same = |part: &[f32], second: f64| {
        let (lag, alike) = place(part, &theirs, (second * rate).round() as i64);
        // AAC fills in some of the noise by chance, so it is never quite the same
        let enough = if file == "song.m4a" || file.ends_with("aac") { 0.9 } else { 0.9999 };
        assert!(lag == 0 && alike > enough, "{file} from {second} s: {lag} frames off, {alike} alike");
    };
    // Before anything was read to the end, and again after that
    for second in [12.345, 3.0] {
        sound.jump(second).unwrap();
        same(&left(&mut sound, 6000), second);
    }
    sound.jump(0.0).unwrap();
    let whole = left(&mut sound, usize::MAX);
    same(&whole, 0.0);
    same(&whole[whole.len() - 12000..], (whole.len() - 12000) as f64 / rate);
    // FFmpeg's own AAC length is rounded up to a whole packet, and the end of a WebM file isn't trimmed
    let longer = whole.len() as i64 - theirs.len() as i64;
    assert!(if file == "song.webm" { (0..960).contains(&longer) } else if file == "song.m4a" { whole.len() == 23 * 44100 } else { longer == 0 }, "{file}: {longer} frames longer");
    for second in [0.0, 22.5, 7.77, 0.1, 21.0] {
        sound.jump(second).unwrap();
        same(&left(&mut sound, 6000), second);
    }
    sound.jump(23.5).unwrap();
    assert!(left(&mut sound, 1).is_empty());

    sound.jump(5.0).unwrap();
    sound.stop_at(6.5);
    assert_eq!(left(&mut sound, usize::MAX).len(), (1.5 * rate) as usize);
}

macro_rules! compare {
    ($($name:ident $file:literal)*) => { $(#[test] fn $name() { compare($file); })* };
}
compare! {
    mp3 "song.mp3"
    mp3_with_a_varying_rate "varying.mp3"
    m4a "song.m4a"
    alac "lossless.m4a"
    flac "song.flac"
    vorbis "song.ogg"
    opus "song.opus"
    wav "song.wav"
    webm "song.webm"
    aac "song.aac"
}

#[test]
fn every_side_of_surround_sound_is_heard_where_it_belongs() {
    let folder = Folder::new("surround");
    for (file, codec) in [("s.opus", "-c:a libopus -mapping_family 1 -b:a 400k"), ("s.webm", "-c:a libopus -mapping_family 1 -b:a 400k"), ("s.flac", "-c:a flac"), ("s.ogg", "-c:a libvorbis")] {
        for (place, sides) in [("FL", [true, false]), ("FR", [false, true]), ("FC", [true, true]), ("BL", [true, false]), ("BR", [false, true]), ("LFE", [false, false])] {
            folder.ffmpeg(&format!("-f lavfi -i sine=frequency=60:duration=1:sample_rate=48000 -af pan=5.1|{place}=c0 {codec} {file}"));
            let mut sound = open(&folder.0.join(file));
            let mut loudest = [0f32; 2];
            while let Some(frames) = sound.read().unwrap() {
                frames.iter().for_each(|frame| (0..2).for_each(|side| loudest[side] = loudest[side].max(frame[side].abs())));
            }
            assert_eq!(loudest.map(|loud| loud > 0.02), sides, "{place} in {file}: {loudest:?}");
        }
    }
}

/// Changes these bytes, which must be there once
fn change(path: &std::path::Path, from: &[u8], to: &[u8]) {
    let mut bytes = std::fs::read(path).unwrap();
    let places: Vec<usize> = (0..bytes.len() - from.len()).filter(|at| bytes[*at..].starts_with(from)).collect();
    assert_eq!(places.len(), 1);
    bytes[places[0]..places[0] + to.len()].copy_from_slice(to);
    std::fs::write(path, bytes).unwrap();
}

#[test]
fn aac_that_cannot_be_played_says_so() {
    let folder = Folder::new("aac");
    let path = folder.noise(1.0, "-ac 6 -c:a aac", "surround.m4a");
    let error = Sound::open(std::fs::File::open(path).unwrap(), "surround.m4a").err().unwrap();
    assert_eq!(error, "Cannot open surround.m4a: this kind of AAC (HE-AAC or surround) can't be played yet");
    // Half as many frames a second as the file promises, as in some HE-AAC files
    let path = folder.noise(1.0, "-ac 2 -c:a aac", "half.m4a");
    change(&path, &[5, 0x80, 0x80, 0x80, 5, 0x12, 0x10], &[5, 0x80, 0x80, 0x80, 5, 0x13, 0x90]);
    assert_eq!(open(&path).read().unwrap_err(), "Cannot play half.m4a: this kind of AAC (HE-AAC or surround) can't be played yet");
}

#[test]
fn sound_that_starts_late_is_not_skipped() {
    let folder = Folder::new("late");
    for file in ["late.webm", "late.ogg"] {
        let path = folder.noise(3.0, "-c:a libopus -output_ts_offset 2", file);
        let mut sound = open(&path);
        sound.jump(1.0).unwrap();
        assert!(left(&mut sound, usize::MAX).len() >= 2 * 48000, "{file}");
    }
}

/// Audio that is still arriving
struct Arriving(std::io::Cursor<Vec<u8>>);

impl std::io::Read for Arriving {
    fn read(&mut self, to: &mut [u8]) -> std::io::Result<usize> {
        self.0.read(to)
    }
}
impl std::io::Seek for Arriving {
    fn seek(&mut self, _: std::io::SeekFrom) -> std::io::Result<u64> {
        Err(std::io::ErrorKind::Unsupported.into())
    }
}
impl symphonia::core::io::MediaSource for Arriving {
    fn is_seekable(&self) -> bool {
        false
    }
    fn byte_len(&self) -> Option<u64> {
        None
    }
}

#[test]
fn a_song_that_is_still_arriving_only_jumps_ahead() {
    let folder = Folder::new("arriving");
    let path = folder.noise(5.0, "-ac 2 -c:a libopus", "song.webm");
    let theirs = folder.decoded("song.webm");
    let arriving = Arriving(std::io::Cursor::new(std::fs::read(path).unwrap()));
    let mut sound = Sound::from_source(arriving, "song.webm").unwrap();
    sound.jump(0.0).unwrap();
    let start = left(&mut sound, 6000).len();
    assert!(sound.jump(0.0).is_err());
    // It goes on where it was, and not from the start
    let (lag, alike) = place(&left(&mut sound, 6000), &theirs, start as i64);
    assert!(lag == 0 && alike > 0.9999, "{lag} {alike}");
    sound.jump(3.0).unwrap();
    let (lag, alike) = place(&left(&mut sound, 6000), &theirs, 3 * 48000);
    assert!(lag == 0 && alike > 0.9999, "{lag} {alike}");
}
