//! Reads what an audio file says about itself.

use crate::chapters::{self, Chapter};
use crate::left_out;
use std::io::{Read, Seek, SeekFrom};
use symphonia::core::formats::{probe::Hint, FormatReader, TrackType};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::well_known::METADATA_ID_ID3V1;
use symphonia::core::meta::{ChapterGroup, ChapterGroupItem, MetadataRevision, StandardTag, StandardVisualKey, Tag};

#[derive(Clone, Debug, PartialEq)]
pub struct Cover {
    pub bytes: Vec<u8>,
    /// "jpg", "png", "webp" or "gif"
    pub ending: &'static str,
}

/// Text that isn't there is empty, a number is 0.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Info {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub genre: String,
    pub narrator: String,
    pub description: String,
    pub year: u32,
    pub track: u32,
    pub seconds: f64,
    pub bytes: u64,
    /// Of the whole file, in bits per second
    pub bitrate: u64,
    pub sample_rate: u32,
    pub channels: u32,
    pub cover: Option<Cover>,
    pub chapters: Vec<Chapter>,
}

/// Larger covers are left out, as in today's app
const LARGEST_COVER: usize = 4_000_000;
/// Where symphonia puts the name that a program made up, in an MP3 file
const TXXX_DESCRIPTION: &str = "DESCRIPTION";

/// An open file as symphonia wants it
pub struct Source<R> {
    file: R,
    at: u64,
    size: u64,
    hide: Option<u64>,
}

impl<R: Read + Seek> Source<R> {
    /// From the beginning of the file
    pub fn new(mut file: R) -> std::io::Result<Source<R>> {
        let hide = left_out::read(&mut file).ok().and_then(|found| found.hide);
        Source::hiding(file, hide)
    }

    fn hiding(mut file: R, hide: Option<u64>) -> std::io::Result<Source<R>> {
        let size = file.seek(SeekFrom::End(0))?;
        file.rewind()?;
        Ok(Source { file, at: 0, size, hide })
    }
}

impl<R: Read> Read for Source<R> {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        let count = self.file.read(into)?;
        if let Some(place) = self.hide.and_then(|hide| hide.checked_sub(self.at)).filter(|place| *place < count as u64) {
            into[place as usize] ^= 1;
        }
        self.at += count as u64;
        Ok(count)
    }
}

impl<R: Seek> Seek for Source<R> {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        self.at = self.file.seek(to)?;
        Ok(self.at)
    }
}

impl<R: Read + Seek + Send + Sync> MediaSource for Source<R> {
    fn is_seekable(&self) -> bool {
        true
    }
    fn byte_len(&self) -> Option<u64> {
        Some(self.size)
    }
}

/// Reads a file from its beginning. `name` is only a hint: what's in the file decides.
pub fn read(mut file: impl Read + Seek + Send + Sync, name: &str) -> Result<Info, String> {
    let failed = |error: &dyn std::fmt::Display| format!("Cannot open {name}: {error}");
    // Chapters that can't be read don't cost the book itself
    let mut chapters = chapters::read(&mut file).unwrap_or_default();
    let left_out = left_out::read(&mut file).unwrap_or_default();
    if chapters.is_empty() {
        chapters = left_out.chapters;
    }
    let source = Source::hiding(file, left_out.hide).map_err(|e| failed(&e))?;
    let size = source.size;
    let mut hint = Hint::new();
    if let Some((_, ending)) = name.rsplit_once('.') {
        hint.with_extension(&ending.to_lowercase());
    }
    let stream = MediaSourceStream::new(Box::new(source), Default::default());
    let mut format = symphonia::default::get_probe().probe(&hint, stream, Default::default(), Default::default()).map_err(|e| failed(&e))?;

    let mut info = Info { bytes: size, ..Info::default() };
    sound(&mut *format, &mut info).ok_or_else(|| failed(&"there is no sound in it"))?;
    if info.seconds > 0.0 {
        info.bitrate = (size as f64 * 8.0 / info.seconds) as u64;
    }
    if chapters.is_empty() {
        if let Some(group) = format.chapters() {
            flatten(group, &mut chapters);
        }
    }
    // A chapter that doesn't say where it ends goes on until the next
    for index in 0..chapters.len() {
        if chapters[index].end.is_nan() {
            chapters[index].end = chapters.get(index + 1).map_or(info.seconds, |next| next.start);
        }
    }
    info.chapters = chapters;
    let mut metadata = format.metadata();
    let mut found = Found::default();
    // The old tags at the end of an MP3 file cut everything off after 30 letters, and symphonia gives
    // them first, so they only count for what nothing else says
    let mut old = Vec::new();
    while let Some(revision) = metadata.current() {
        if revision.info.metadata == METADATA_ID_ID3V1 {
            old.push(revision.clone());
        } else {
            found.add(revision);
        }
        if metadata.pop().is_none() {
            break;
        }
    }
    old.iter().for_each(|revision| found.add(revision));
    for (name, text) in &left_out.tags {
        found.named(name, text);
    }
    found.fill(&mut info);
    Ok(info)
}

/// The length and kind of the sound. None if there is no sound.
fn sound(format: &mut dyn FormatReader, info: &mut Info) -> Option<()> {
    let track = format.default_track(TrackType::Audio)?;
    let id = track.id;
    if let Some(sound) = track.codec_params.as_ref().and_then(|codec| codec.audio()) {
        info.sample_rate = sound.sample_rate.unwrap_or(0);
        info.channels = sound.channels.as_ref().map_or(0, |channels| channels.count() as u32);
    }
    let base = track.time_base;
    let seconds = |ticks: u64| base.and_then(|base| base.calc_time(symphonia::core::units::Timestamp::new(ticks as i64))).map(|time| time.as_secs_f64());
    let media = format.media_info();
    let whole = || Some(media.time_base?.calc_time(symphonia::core::units::Timestamp::new(media.duration?.get() as i64))?.as_secs_f64());
    let known = track.duration.and_then(|length| seconds(length.get())).filter(|length| *length > 0.0).or_else(whole);
    info.seconds = match known {
        Some(length) if length > 0.0 => length,
        // Some files don't say how long they are, so count
        _ => {
            let mut ticks = 0;
            while let Ok(Some(packet)) = format.next_packet() {
                if packet.track_id == id {
                    ticks += packet.dur.get();
                }
            }
            seconds(ticks).unwrap_or(0.0)
        }
    };
    Some(())
}

fn flatten(group: &ChapterGroup, chapters: &mut Vec<Chapter>) {
    for item in &group.items {
        match item {
            ChapterGroupItem::Group(group) => flatten(group, chapters),
            ChapterGroupItem::Chapter(chapter) => {
                let title = chapter.tags.iter().find_map(|tag| match &tag.std {
                    Some(StandardTag::ChapterTitle(title) | StandardTag::TrackTitle(title)) => Some(title.to_string()),
                    _ => None,
                });
                chapters.push(Chapter { title: title.unwrap_or_default(), start: chapter.start_time.as_secs_f64(), end: chapter.end_time.map_or(f64::NAN, |end| end.as_secs_f64()) });
            }
        }
    }
}

/// The first of each kind of tag counts.
#[derive(Default)]
struct Found {
    title: Option<String>,
    artist: Option<String>,
    author: Option<String>,
    album: Option<String>,
    genre: Option<String>,
    narrator: Option<String>,
    composer: Option<String>,
    description: Option<String>,
    date: Option<String>,
    track: Option<String>,
    cover: Option<(bool, Cover)>,
}

impl Found {
    fn add(&mut self, revision: &MetadataRevision) {
        // Ogg files keep their tags with the sound
        let parts = || std::iter::once(&revision.media).chain(revision.per_track.iter().map(|track| &track.metadata));
        for tag in parts().flat_map(|part| &part.tags) {
            self.tag(tag);
        }
        for picture in parts().flat_map(|part| &part.visuals) {
            let front = picture.usage == Some(StandardVisualKey::FrontCover);
            if self.cover.as_ref().is_some_and(|(is_front, _)| *is_front || !front) || picture.data.len() > LARGEST_COVER {
                continue;
            }
            if let Some(ending) = picture_kind(&picture.data) {
                self.cover = Some((front, Cover { bytes: picture.data.to_vec(), ending }));
            }
        }
    }

    fn tag(&mut self, tag: &Tag) {
        let name = tag.raw.key.as_str();
        match &tag.std {
            Some(StandardTag::TrackTitle(text)) => self.named("title", text),
            Some(StandardTag::Artist(text)) => self.named("artist", text),
            Some(StandardTag::Album(text)) => self.named("album", text),
            Some(StandardTag::Genre(text)) => self.named("genre", text),
            Some(StandardTag::Narrator(text)) => self.named("narrator", text),
            Some(StandardTag::Composer(text)) => self.named("composer", text),
            // In an MP4 file this is the composer
            Some(StandardTag::Writer(text)) if name == "\u{a9}wrt" => self.named("composer", text),
            Some(StandardTag::Description(text)) => self.named("description", text),
            Some(StandardTag::Author(text)) => self.named("author", text),
            // Day and month without the year
            Some(StandardTag::RecordingDate(_)) if name == "TDAT" => {}
            Some(StandardTag::RecordingDate(text) | StandardTag::ReleaseDate(text)) => self.named("date", text),
            Some(StandardTag::RecordingYear(year) | StandardTag::ReleaseYear(year)) => self.named("date", &year.to_string()),
            Some(StandardTag::TrackNumber(number)) => self.named("track", &number.to_string()),
            _ => {
                // Names that a program made up. MP3 files keep them beside the text, WebM files put
                // "ALBUM@" before them, M4A files "----:com.apple.iTunes:".
                let beside = tag.raw.sub_fields.iter().flatten().find(|field| field.field == TXXX_DESCRIPTION);
                let name = beside.map_or_else(|| name.to_owned(), |field| field.value.to_string());
                self.named(&name.rsplit([':', '@']).next().unwrap_or_default().to_lowercase(), &tag.raw.value.to_string());
            }
        }
    }

    fn named(&mut self, name: &str, text: &str) {
        let place = match name {
            "title" => &mut self.title,
            "artist" => &mut self.artist,
            "author" => &mut self.author,
            "album" => &mut self.album,
            "genre" => &mut self.genre,
            "narrator" => &mut self.narrator,
            "composer" => &mut self.composer,
            "description" => &mut self.description,
            "date" => &mut self.date,
            "track" | "part_number" => &mut self.track,
            _ => return,
        };
        if place.is_none() && !text.trim().is_empty() {
            *place = Some(text.trim().to_owned());
        }
    }

    fn fill(self, info: &mut Info) {
        info.title = self.title.unwrap_or_default();
        info.artist = self.artist.or(self.author).unwrap_or_default();
        info.album = self.album.unwrap_or_default();
        info.genre = self.genre.unwrap_or_default();
        info.narrator = self.narrator.or(self.composer).unwrap_or_default();
        info.description = self.description.unwrap_or_default();
        info.year = self.date.and_then(|date| date.get(..4)?.parse().ok()).unwrap_or(0);
        info.track = self.track.and_then(|track| track.split('/').next()?.trim().parse().ok()).unwrap_or(0);
        info.cover = self.cover.map(|(_, cover)| cover);
    }
}

fn picture_kind(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0xff, 0xd8, 0xff, ..] => Some("jpg"),
        [0x89, b'P', b'N', b'G', ..] => Some("png"),
        [b'G', b'I', b'F', b'8', ..] => Some("gif"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("webp"),
        _ => None,
    }
}
