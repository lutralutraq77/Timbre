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
        let enough = if file.ends_with("m4a") || file.ends_with("aac") { 0.9 } else { 0.9999 };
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
    flac "song.flac"
    vorbis "song.ogg"
    opus "song.opus"
    wav "song.wav"
    webm "song.webm"
    aac "song.aac"
}
