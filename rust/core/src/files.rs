//! Music that comes in and goes out: importing, exporting, and the copies that are kept for playing offline

use crate::downloading::YouTube;
use crate::load::Load;
use crate::{Core, Result};
use std::fs::File;
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use timbre_convert::{convert, file_name, Format, Library, CANCELLED};
use timbre_downloads::{Broken, Online, Remote};
use timbre_library::{Kind, Song};

/// Under this address the web view finds the covers, as in today's app
const COVERS: &str = "https://appassets.androidplatform.net/covers/";

/// What is going on besides playing
#[derive(Default)]
pub struct Work {
    importing: AtomicUsize,
    /// What the screens say about the export that is under way
    export: Mutex<Option<String>>,
    cancel: AtomicBool,
}

impl Work {
    pub fn export(&self) -> Option<String> {
        self.export.lock().unwrap_or_else(|broken| broken.into_inner()).clone()
    }
    fn say(&self, text: Option<String>) {
        *self.export.lock().unwrap_or_else(|broken| broken.into_inner()) = text;
    }
    pub fn cancel_export(&self) {
        self.cancel.store(true, SeqCst);
    }
    pub fn busy(&self) -> bool {
        self.importing.load(SeqCst) > 0 || self.export().is_some()
    }

    /// One export at a time. It is over when the answer is dropped.
    fn export_begins(&self, text: &str) -> Result<Exporting<'_>> {
        let mut export = self.export.lock().unwrap_or_else(|broken| broken.into_inner());
        if export.is_some() {
            return Err("Wait for the current export to finish.".into());
        }
        *export = Some(text.into());
        self.cancel.store(false, SeqCst);
        Ok(Exporting(self))
    }
}

struct Exporting<'a>(&'a Work);
impl Drop for Exporting<'_> {
    fn drop(&mut self) {
        self.0.say(None);
    }
}

struct Importing<'a>(&'a Work);
impl Drop for Importing<'_> {
    fn drop(&mut self) {
        self.0.importing.fetch_sub(1, SeqCst);
    }
}

/// A song that has been played to its end is all here: the offline cache takes its copy from that
pub struct Played(pub Arc<Load>);

impl Online for Played {
    type Stream = ();
    async fn open(&self, _id: &str) -> Result<Remote<()>> {
        Ok(Remote { size: self.0.length().ok_or("The song isn't all here.")?, stream: () })
    }
    async fn read(&self, _stream: &mut (), at: u64) -> std::result::Result<Vec<u8>, Broken<()>> {
        self.0.copy(at).map_err(|e| Broken::Failed(e.to_string()))
    }
}

fn format(name: &str) -> Result<Format> {
    Format::ALL.into_iter().find(|format| format.name() == name).ok_or_else(|| format!("Timbre can't export as {name}."))
}

struct Stage(PathBuf);
impl Drop for Stage {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

impl Core {
    /// Copies one file that the user chose into the library, and says how many songs or chapters are in it
    pub fn import(&self, file: File, name: &str, book: bool) -> Result<usize> {
        self.work.importing.fetch_add(1, SeqCst);
        let _busy = Importing(&self.work);
        let covers = self.audio.with_file_name("covers");
        let new = timbre_files::import(file, name, book, &self.audio, &covers, COVERS)?;
        let count = new.songs.len();
        self.store.add(new.songs, new.files);
        Ok(count)
    }

    /// Where the sound of a song is. One from YouTube is fetched into the offline cache first.
    fn file_of(&self, song: &Song) -> Result<PathBuf> {
        if song.kind != Kind::Youtube {
            return self.store.path(&song.id).filter(|path| path.exists()).ok_or("This file is not on this device.".into());
        }
        if let Some(path) = self.store.download_of(&song.id) {
            return Ok(path);
        }
        let source = YouTube::new(self.engine.clone(), song);
        let cancelled = async {
            while !self.work.cancel.load(SeqCst) {
                tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            }
        };
        self.runtime.block_on(async {
            tokio::select! {
                path = self.cache.keep(&source, &song.id) => path,
                () = cancelled => Err(CANCELLED.into()),
            }
        })
    }

    /// Gets a song ready to be saved, and says what to call the file
    pub fn export_name(&self, song: Song, as_format: &str) -> Result<String> {
        let format = format(as_format)?;
        let _busy = self.work.export_begins("Saving audio…")?;
        let song = self.store.full(song);
        file_name(&song, &self.file_of(&song)?, format)
    }

    pub fn export_song(&self, mut out: File, song: Song, as_format: &str) -> Result<()> {
        let format = format(as_format)?;
        let _busy = self.work.export_begins("Saving audio…")?;
        let song = self.store.full(song);
        let file = self.file_of(&song)?;
        let stage = Stage(self.scratch.join("saving-audio"));
        let from = if format == Format::Original {
            &file
        } else {
            convert(&song, &file, format, &stage.0, &self.work.cancel)?;
            &stage.0
        };
        let copied = File::open(from).and_then(|mut from| io::copy(&mut from, &mut out)).map_err(|e| format!("Could not save audio: {e}"))?;
        if copied > 0 { Ok(()) } else { Err("Could not save audio".into()) }
    }

    /// Writes the library as it is now into a ZIP file, without the music
    pub fn copy_library(&self, out: File) -> Result<()> {
        self.save();
        self.store.copy(out).map_err(|e| format!("Could not save the copy: {e}"))
    }

    /// Writes songs of the library into a ZIP file. If it fails, what is in `out` is of no use.
    pub fn export_library(&self, out: File, ids: &[String], as_format: &str) -> Result<()> {
        let format = format(as_format)?;
        let _busy = self.work.export_begins("Preparing export…")?;
        let songs = self.store.some(ids);
        let mut zip = Library::new(io::BufWriter::with_capacity(1 << 18, out), format, &self.scratch, &self.work.cancel);
        for (at, song) in songs.iter().enumerate() {
            self.work.say(Some(format!("Exporting {}/{} files…", at + 1, songs.len())));
            zip.add(song, &self.file_of(song).map_err(|why| format!("Cannot export {}: {why}", song.title))?)?;
        }
        io::Write::flush(&mut zip.finish()?).map_err(|e| format!("Could not save ZIP: {e}"))
    }
}
