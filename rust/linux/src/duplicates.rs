//! Finds the same recording in different files by listening to it. Each file becomes a list of sound
//! prints (after Haitsma and Kalker, 2002), which survive other tags and formats.

use crate::ffmpeg;
use crate::tasks::Working;
use std::collections::HashMap;
use std::f64::consts::PI;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::Mutex;

const RATE: usize = 5512;
const FRAME: usize = 2048;
const HOP: usize = 256;
const SECONDS: &str = "60";
const BANDS: usize = 33;
/// How many bits may differ
const MOST_WRONG: f64 = 0.25;
/// In seconds
const LENGTH_GAP: f64 = 3.0;
const STEP: usize = 8;
/// A print that is in more places says nothing
const COMMON: usize = 200;

pub struct File {
    pub id: String,
    pub path: PathBuf,
    /// In seconds
    pub length: f64,
}

struct Ear {
    window: Vec<f64>,
    cos: Vec<f64>,
    sin: Vec<f64>,
    edges: Vec<usize>,
}

impl Ear {
    fn new() -> Ear {
        let turn = |at: usize| 2.0 * PI * at as f64 / FRAME as f64;
        Ear {
            window: (0..FRAME).map(|at| 0.5 - 0.5 * turn(at).cos()).collect(),
            cos: (0..FRAME / 2).map(|at| turn(at).cos()).collect(),
            sin: (0..FRAME / 2).map(|at| -turn(at).sin()).collect(),
            edges: (0..=BANDS).map(|at| (300.0 * (2000.0f64 / 300.0).powf(at as f64 / BANDS as f64) * FRAME as f64 / RATE as f64).round() as usize).collect(),
        }
    }

    fn fourier(&self, re: &mut [f64], im: &mut [f64]) {
        for at in 0..FRAME {
            let other = at.reverse_bits() >> (usize::BITS - FRAME.trailing_zeros());
            if other > at {
                re.swap(at, other);
            }
        }
        im.fill(0.0);
        let mut size = 2;
        while size <= FRAME {
            let (half, step) = (size / 2, FRAME / size);
            for start in (0..FRAME).step_by(size) {
                for k in 0..half {
                    let (a, b, t) = (start + k, start + k + half, k * step);
                    let r = re[b] * self.cos[t] - im[b] * self.sin[t];
                    let i = re[b] * self.sin[t] + im[b] * self.cos[t];
                    (re[b], im[b]) = (re[a] - r, im[a] - i);
                    re[a] += r;
                    im[a] += i;
                }
            }
            size *= 2;
        }
    }

    /// Silent moments are 0 and never compared
    fn prints(&self, sound: &[i16]) -> Vec<u32> {
        let (mut re, mut im) = (vec![0.0; FRAME], vec![0.0; FRAME]);
        let (mut last, mut bands) = ([0.0; BANDS], [0.0; BANDS]);
        let mut prints = Vec::new();
        for (number, frame) in sound.windows(FRAME).step_by(HOP).enumerate() {
            let mut energy = 0.0;
            for (at, sample) in frame.iter().enumerate() {
                let sample = f64::from(*sample);
                energy += sample * sample;
                re[at] = sample * self.window[at];
            }
            self.fourier(&mut re, &mut im);
            for (band, edge) in bands.iter_mut().zip(self.edges.windows(2)) {
                *band = (edge[0]..edge[1]).map(|at| re[at] * re[at] + im[at] * im[at]).sum();
            }
            if number > 0 {
                let loud = energy / FRAME as f64 > 100.0;
                let bit = |at: usize| u32::from(bands[at] - bands[at + 1] - (last[at] - last[at + 1]) > 0.0) << at;
                prints.push(if loud { (0..BANDS - 1).map(bit).sum() } else { 0 });
            }
            last = bands;
        }
        prints
    }
}

/// How many bits differ when `b` begins `lag` prints later
fn difference(a: &[u32], b: &[u32], lag: isize) -> f64 {
    let (mut wrong, mut compared) = (0, 0);
    let start = (-lag).max(0) as usize;
    for (at, print) in a.iter().enumerate().skip(start) {
        let Some(other) = b.get((at as isize + lag) as usize) else { break };
        if *print != 0 && *other != 0 {
            wrong += (print ^ other).count_ones();
            compared += 1;
        }
    }
    let enough = (a.len().min(b.len()) as f64 * 0.5).max(40.0);
    if f64::from(compared) >= enough { f64::from(wrong) / f64::from(compared) / 32.0 } else { 1.0 }
}

fn root(parent: &mut [usize], mut at: usize) -> usize {
    while parent[at] != at {
        parent[at] = parent[parent[at]];
        at = parent[at];
    }
    at
}

/// Groups of those that hold the same recording
fn alike(items: &[(f64, Vec<u32>)]) -> Vec<Vec<usize>> {
    let mut places: HashMap<u32, Vec<(usize, usize)>> = HashMap::new();
    let mut parent: Vec<usize> = (0..items.len()).collect();
    for (at, (length, prints)) in items.iter().enumerate() {
        let mut lags: HashMap<(usize, isize), usize> = HashMap::new();
        for (position, print) in prints.iter().enumerate().filter(|(_, print)| **print != 0) {
            for (other, place) in places.get(print).into_iter().flatten() {
                if (items[*other].0 - length).abs() <= LENGTH_GAP {
                    *lags.entry((*other, position as isize - *place as isize)).or_default() += 1;
                }
            }
        }
        let mut lags: Vec<_> = lags.into_iter().collect();
        lags.sort_by_key(|(key, count)| (std::cmp::Reverse(*count), *key));
        for ((other, lag), _) in lags.into_iter().take(50) {
            let (one, two) = (root(&mut parent, other), root(&mut parent, at));
            if one != two && difference(&items[other].1, prints, lag) <= MOST_WRONG {
                parent[two] = one;
            }
        }
        for (position, print) in prints.iter().enumerate().step_by(STEP).filter(|(_, print)| **print != 0) {
            let list = places.entry(*print).or_default();
            if list.len() < COMMON {
                list.push((at, position));
            }
        }
    }
    let mut groups: Vec<Vec<usize>> = vec![Vec::new(); items.len()];
    for at in 0..items.len() {
        groups[root(&mut parent, at)].push(at);
    }
    groups.retain(|group| group.len() > 1);
    groups
}

fn listen(ear: &Ear, file: &File, working: &Working) -> Option<Vec<u32>> {
    let mut bytes = Vec::new();
    let rate = RATE.to_string();
    let arguments = ["-loglevel", "error", "-t", SECONDS, "-i", file.path.to_str()?, "-map", "0:a:0", "-ac", "1", "-ar", &rate, "-f", "s16le", "-"];
    let done = ffmpeg::run(&arguments, &working.cancel, |piece| bytes.extend_from_slice(piece)).ok()?;
    let sound: Vec<i16> = bytes.chunks_exact(2).map(|two| i16::from_le_bytes([two[0], two[1]])).collect();
    done.good.then(|| ear.prints(&sound))
}

/// Groups of ids, and how many files could not be read
pub fn find(files: &[File], working: &Working) -> Result<(Vec<Vec<String>>, usize), String> {
    // Asked first: without it, every file would seem to be broken
    ffmpeg::run(&["-version"], &working.cancel, |_| {})?;
    let (ear, next, done) = (Ear::new(), AtomicUsize::new(0), AtomicUsize::new(0));
    let heard: Mutex<Vec<(usize, Vec<u32>)>> = Mutex::default();
    std::thread::scope(|scope| {
        for _ in 0..3 {
            scope.spawn(|| while let Some(file) = files.get(next.fetch_add(1, SeqCst)) {
                if working.cancelled() {
                    break;
                }
                if let Some(prints) = listen(&ear, file, working) {
                    let at = files.iter().position(|other| std::ptr::eq(other, file)).unwrap_or_default();
                    heard.lock().unwrap().push((at, prints));
                }
                working.at(done.fetch_add(1, SeqCst) + 1, files.len());
            });
        }
    });
    if working.cancelled() {
        return Err(crate::tasks::CANCELLED.into());
    }
    let mut heard = heard.into_inner().unwrap();
    heard.sort_by_key(|(at, _)| *at);
    let (which, items): (Vec<usize>, Vec<_>) = heard.into_iter().map(|(at, prints)| (at, (files[at].length, prints))).unzip();
    let groups = alike(&items).into_iter().map(|group| group.into_iter().map(|at| files[which[at]].id.clone()).collect()).collect();
    Ok((groups, files.len() - which.len()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::care::tests::{folder, make, song};
    use crate::tasks::Tasks;

    #[test]
    fn the_same_recording_is_found_across_formats_and_small_offsets() {
        let folder = folder("duplicates");
        let at = |name: &str| folder.join(name).to_str().unwrap().to_string();
        song(&folder.join("a.wav"), 1, 30);
        song(&folder.join("b.wav"), 2, 30);
        make(&["-i", &at("a.wav"), "-c:a", "libmp3lame", "-b:a", "96k", &at("a.mp3")]);
        make(&["-i", &at("a.wav"), "-c:a", "libopus", "-b:a", "64k", &at("a.opus")]);
        make(&["-i", &at("a.wav"), "-af", "adelay=700,volume=0.5", &at("late.flac")]);
        make(&["-i", &at("a.wav"), "-t", "15", &at("half.flac")]);
        for name in ["quiet1.flac", "quiet2.flac"] {
            make(&["-f", "lavfi", "-i", "anullsrc", "-t", "30", &at(name)]);
        }
        std::fs::write(folder.join("broken.mp3"), "no").unwrap();
        let files: Vec<File> = ["a.mp3", "a.opus", "a.wav", "b.wav", "broken.mp3", "half.flac", "late.flac", "quiet1.flac", "quiet2.flac"].into_iter()
            .map(|name| File { id: name.into(), path: folder.join(name), length: if name == "half.flac" { 15.0 } else { 30.0 } }).collect();
        let tasks = Tasks::default();
        let found = find(&files, &tasks.begin("Listening").unwrap()).unwrap();
        assert_eq!(found, (vec![["a.mp3", "a.opus", "a.wav", "late.flac"].map(String::from).to_vec()], 1));
        std::fs::remove_dir_all(folder).unwrap();
    }
}
