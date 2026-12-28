//! Exports songs as they are, as MP3 or as Opus: one song, or many in a ZIP file.

use crate::{mp3, mp3::Mp3, opus, opus::Opus, resample::Resampler, zip, Frame, Sound};
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use timbre_library::Song;

pub const CANCELLED: &str = "Export cancelled";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Original,
    Mp3,
    Opus,
}

impl Format {
    pub const ALL: [Format; 3] = [Format::Original, Format::Mp3, Format::Opus];

    /// As the user sees it
    pub fn name(self) -> &'static str {
        match self {
            Format::Original => "Original",
            Format::Mp3 => "MP3 320",
            Format::Opus => "Opus 128",
        }
    }
}

fn go_on(cancel: &AtomicBool) -> Result<(), String> {
    if cancel.load(Ordering::Relaxed) { Err(CANCELLED.into()) } else { Ok(()) }
}

/// Removes a file that isn't needed, or didn't get finished
struct Temporary(PathBuf);

impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// Makes an MP3 or Opus file of a song, or of one chapter of an audiobook. For `Original` there is
/// nothing to make: `file` is the export. If it fails or is cancelled, nothing is left at `to`.
pub fn convert(song: &Song, file: &Path, format: Format, to: &Path, cancel: &AtomicBool) -> Result<(), String> {
    go_on(cancel)?;
    let failed = |why: String| if why == CANCELLED { why } else { format!("Cannot convert {}: {why}", song.title) };
    let out = Temporary(to.into());
    let write = File::create(to).map_err(|e| failed(e.to_string()))?;
    encode(song, file, format, BufWriter::new(write), cancel).map_err(failed)?;
    std::mem::forget(out);
    Ok(())
}

enum Encoder<W: Write + Seek> {
    Mp3(Mp3<W>),
    Opus(Opus<W>),
}

impl<W: Write + Seek> Encoder<W> {
    fn push(&mut self, frames: &[Frame]) -> Result<(), String> {
        match self {
            Encoder::Mp3(mp3) => mp3.push(frames),
            Encoder::Opus(opus) => opus.push(frames),
        }
    }
}

fn encode(song: &Song, file: &Path, format: Format, out: impl Write + Seek, cancel: &AtomicBool) -> Result<(), String> {
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    let mut sound = Sound::open(File::open(file).map_err(|e| e.to_string())?, &name)?;
    if song.end_time > 0.0 {
        sound.stop_at(song.end_time);
    }
    if song.start_time > 0.0 {
        sound.jump(song.start_time)?;
    }

    let channels = sound.channels().clamp(1, 2);
    let (mut encoder, rate) = match format {
        Format::Original => return Err("it stays as it is".into()),
        Format::Mp3 => {
            let rate = mp3::rate_for(sound.rate());
            (Encoder::Mp3(Mp3::new(out, channels, rate, &tags(song, ["TIT2", "TPE1", "TALB", "TDRC", "TRCK"]))?), rate)
        }
        Format::Opus => {
            let tags = tags(song, ["TITLE", "ARTIST", "ALBUM", "DATE", "TRACKNUMBER"]);
            (Encoder::Opus(Opus::new(out, channels, sound.rate(), 128_000, &tags)?), opus::RATE)
        }
    };
    let mut resampler = Resampler::new(sound.rate(), rate);
    let (mut frames, mut any) = (Vec::new(), false);
    while let Some(piece) = sound.read()? {
        go_on(cancel)?;
        any = true;
        frames.clear();
        resampler.push(piece, &mut frames);
        // A damaged file can give what is no number, which LAME refuses
        frames.iter_mut().flatten().filter(|sample| !sample.is_finite()).for_each(|sample| *sample = 0.0);
        encoder.push(&frames)?;
    }
    if !any {
        return Err("there is no sound in it".into());
    }
    frames.clear();
    resampler.finish(&mut frames);
    encoder.push(&frames)?;
    let mut out = match encoder {
        Encoder::Mp3(mp3) => mp3.finish()?,
        Encoder::Opus(opus) => opus.finish()?,
    };
    out.flush().map_err(|e| e.to_string())
}

/// What Timbre knows about the song, under the names that this kind of file uses
fn tags<'n>(song: &Song, [title, artist, album, year, track]: [&'n str; 5]) -> Vec<(&'n str, String)> {
    let number = |number: f64| if number >= 1.0 { format!("{number:.0}") } else { String::new() };
    let known_artist = if song.artist == "Unknown artist" { "" } else { &song.artist };
    let all = [(title, song.title.clone()), (artist, known_artist.into()), (album, song.album.clone()), (year, number(song.year)), (track, number(song.track_number))];
    all.into_iter().filter(|(_, value)| !value.is_empty()).collect()
}

/// A name that every system takes
pub fn safe(text: &str) -> String {
    let name: String = text.chars().map(|c| if c < ' ' || "/\\:*?\"<>|".contains(c) { '_' } else { c }).take(100).collect();
    if name.trim().is_empty() { "Untitled".into() } else { name }
}

/// With the dot. Songs in the offline cache are called `.audio`, so their content decides.
fn ending(file: &Path, format: Format) -> Result<String, String> {
    match format {
        Format::Mp3 => return Ok(".mp3".into()),
        Format::Opus => return Ok(".opus".into()),
        Format::Original => {}
    }
    let ending = file.extension().unwrap_or_default().to_string_lossy();
    if ending != "audio" {
        return Ok(if ending.is_empty() { String::new() } else { format!(".{ending}") });
    }
    let mut start = Vec::new();
    File::open(file).and_then(|file| file.take(4).read_to_end(&mut start)).map_err(|e| format!("Cannot open the song: {e}"))?;
    Ok(if start == [0x1a, 0x45, 0xdf, 0xa3] { ".webm" } else { ".m4a" }.into())
}

/// What to call one exported song
pub fn file_name(song: &Song, file: &Path, format: Format) -> Result<String, String> {
    Ok(safe(&song.title) + &ending(file, format)?)
}

/// Exports many songs into one ZIP file, one after another. If something fails or is cancelled, what
/// was written so far is no ZIP file and should be removed.
pub struct Library<'c, W: Write> {
    zip: zip::Zip<W>,
    format: Format,
    stage: PathBuf,
    cancel: &'c AtomicBool,
    seen: HashSet<PathBuf>,
    count: usize,
}

impl<'c, W: Write> Library<'c, W> {
    /// `stage` is a folder for one converted song at a time.
    pub fn new(out: W, format: Format, stage: &Path, cancel: &'c AtomicBool) -> Library<'c, W> {
        Library { zip: zip::Zip::new(out), format, stage: stage.into(), cancel, seen: HashSet::new(), count: 0 }
    }

    /// Adds a song and gives how many files there are now. The chapters of an audiobook share a file,
    /// which is added only once if it stays as it is.
    pub fn add(&mut self, song: &Song, file: &Path) -> Result<usize, String> {
        go_on(self.cancel)?;
        let mut converted = None;
        let source = if self.format == Format::Original {
            if !self.seen.insert(file.into()) {
                return Ok(self.count);
            }
            file
        } else {
            let id = timbre_files::new_id().map_err(|e| e.to_string())?;
            let to = self.stage.join(format!("timbre-export-{id}"));
            convert(song, file, self.format, &to, self.cancel)?;
            &converted.insert(Temporary(to)).0
        };
        let name = format!("{}-{}-{}{}", self.count + 1, safe(&song.artist), safe(&song.title), ending(file, self.format)?);
        self.store(name, source).map_err(|why| if self.cancel.load(Ordering::Relaxed) { CANCELLED.into() } else { format!("Cannot export {}: {why}", song.title) })?;
        self.count += 1;
        Ok(self.count)
    }

    fn store(&mut self, name: String, file: &Path) -> std::io::Result<()> {
        let mut file = Watched { file: File::open(file)?, cancel: self.cancel };
        let (mut size, mut sum) = (0, zip::Sum::default());
        let mut reader = BufReader::with_capacity(1 << 18, &mut file);
        loop {
            let bytes = std::io::BufRead::fill_buf(&mut reader)?;
            if bytes.is_empty() {
                break;
            }
            sum.add(bytes);
            size += bytes.len() as u64;
            let read = bytes.len();
            std::io::BufRead::consume(&mut reader, read);
        }
        drop(reader);
        file.file.rewind()?;
        self.zip.add(name, size, sum.get(), &mut file)
    }

    pub fn finish(self) -> Result<W, String> {
        go_on(self.cancel)?;
        self.zip.finish().map_err(|e| format!("Cannot export the library: {e}"))
    }
}

/// Stops reading when the user cancels
struct Watched<'c> {
    file: File,
    cancel: &'c AtomicBool,
}

impl Read for Watched<'_> {
    fn read(&mut self, to: &mut [u8]) -> std::io::Result<usize> {
        go_on(self.cancel).map_err(std::io::Error::other)?;
        self.file.read(to)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_that_every_system_takes() {
        assert_eq!(safe("AC/DC: \"Live\"?\n"), "AC_DC_ _Live___");
        assert_eq!(safe("  "), "Untitled");
        assert_eq!(safe(""), "Untitled");
        assert_eq!(safe(&"ö".repeat(120)), "ö".repeat(100));
    }
}
