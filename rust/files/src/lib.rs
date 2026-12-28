//! Turns audio files into songs and audiobook chapters: tags, cover, length and chapters, as today's
//! Android app reads them with FFmpeg. Knows nothing of Android: it takes paths or open files.

mod chapters;
mod import;
mod left_out;
mod tags;
mod write;

pub use chapters::{edges, Chapter};
pub use import::{audio_files, import, is_audio, new_id, usage, Imported, Usage, FORMATS, MOST_FILES};
pub use tags::{read, Cover, Info, Source};
pub use write::{write_tags, Tags, TAGGED};

use std::time::{SystemTime, UNIX_EPOCH};
use timbre_library::{Kind, Song};

/// What the file itself doesn't say
#[derive(Clone, Debug, Default)]
pub struct About<'a> {
    /// For the song. Chapters add `:chapter:` and a number to it.
    pub id: &'a str,
    /// With its ending, which decides how the file is called: "MP3"
    pub file_name: &'a str,
    /// The user is importing audiobooks
    pub book: bool,
    /// Where the cover can be loaded from, empty if there is none
    pub artwork: &'a str,
    /// Milliseconds since 1970
    pub added: f64,
}

/// One song, or the chapters of an audiobook if the file has any
pub fn songs(info: &Info, about: &About) -> Vec<Song> {
    let (name, ending) = about.file_name.rsplit_once('.').unwrap_or((about.file_name, ""));
    let or = |text: &str, other: &str| if text.is_empty() { other.to_owned() } else { text.to_owned() };
    let base = Song {
        id: about.id.into(),
        kind: Kind::Local,
        title: or(&info.title, name),
        artist: or(&info.artist, "Unknown artist"),
        album: info.album.clone(),
        year: info.year as f64,
        track_number: info.track as f64,
        duration: info.seconds,
        format: ending.to_uppercase(),
        size: info.bytes as f64,
        bitrate: info.bitrate as f64,
        sample_rate: info.sample_rate as f64,
        channels: info.channels as f64,
        book: about.book || ending.eq_ignore_ascii_case("m4b") || info.genre.to_lowercase().contains("audiobook"),
        narrator: info.narrator.clone(),
        description: info.description.clone(),
        added: about.added,
        artwork: about.artwork.into(),
        ..Song::default()
    };
    if !base.book || info.chapters.is_empty() {
        return vec![base];
    }
    let chapter = |(index, chapter): (usize, &Chapter)| Song {
        id: format!("{}:chapter:{index}", base.id),
        title: or(&chapter.title, &format!("Chapter {}", index + 1)),
        album: or(&base.album, &base.title),
        track_number: index as f64 + 1.0,
        start_time: chapter.start,
        end_time: chapter.end,
        duration: chapter.end - chapter.start,
        ..base.clone()
    };
    let chapters: Vec<Song> = info.chapters.iter().enumerate().filter(|(_, chapter)| chapter.end > chapter.start).map(chapter).collect();
    if chapters.is_empty() { vec![base] } else { chapters }
}

fn now() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as f64
}
