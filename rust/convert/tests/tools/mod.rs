//! Makes sound files with FFmpeg.
#![allow(dead_code)]

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::Command;
use timbre_convert::Sound;

pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new(name: &str) -> Folder {
        let path = std::env::temp_dir().join(format!("timbre-convert-{}-{name}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        Folder(path)
    }

    pub fn ffmpeg(&self, words: &str) -> Vec<u8> {
        let run = Command::new("ffmpeg").current_dir(&self.0).args(["-hide_banner", "-loglevel", "error", "-y"]).args(words.split_whitespace()).output().expect("ffmpeg is installed");
        assert!(run.status.success(), "{words}: {}", String::from_utf8_lossy(&run.stderr));
        run.stdout
    }

    /// Noise, because only one place in it is like itself
    pub fn noise(&self, seconds: f64, codec: &str, file: &str) -> PathBuf {
        self.ffmpeg(&format!("-f lavfi -i anoisesrc=color=pink:seed=7:amplitude=0.4:sample_rate=44100:duration={seconds} {codec} {file}"));
        self.0.join(file)
    }

    /// The left side, as FFmpeg hears it
    pub fn decoded(&self, file: &str) -> Vec<f32> {
        let bytes = self.ffmpeg(&format!("-i {file} -map 0:a:0 -af pan=mono|c0=c0 -f f32le -"));
        bytes.as_chunks::<4>().0.iter().map(|sample| f32::from_le_bytes(*sample)).collect()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub const FILES: [(&str, &str); 10] = [
    ("-ac 2 -b:a 192k", "song.mp3"),
    ("-ac 2 -q:a 4", "varying.mp3"),
    ("-ac 2 -c:a aac", "song.m4a"),
    ("-ac 2 -c:a alac", "lossless.m4a"),
    ("-ac 2 -c:a flac", "song.flac"),
    ("-ac 2 -c:a libvorbis", "song.ogg"),
    ("-ac 2 -c:a libopus", "song.opus"),
    ("-ac 1 -c:a pcm_s16le", "song.wav"),
    ("-ac 2 -c:a libopus", "song.webm"),
    ("-ac 2 -c:a aac", "song.aac"),
];

pub fn open(path: &Path) -> Sound<'static> {
    Sound::open(File::open(path).unwrap(), path.file_name().unwrap().to_str().unwrap()).unwrap()
}
