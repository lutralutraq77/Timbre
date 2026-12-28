//! Writes what the user says about a song into its file. The sound and everything else in the file
//! stays as it is: only the fields that change are replaced.

mod id3;
mod mp4;
mod ogg;
mod riff;
mod vorbis;

use crate::{read, Info};
use std::fs::File;
use std::io::{self, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::Path;
use symphonia::core::formats::{probe::Hint, TrackType};
use symphonia::core::io::MediaSourceStream;

/// Empty text or a 0 takes the field away, except in the last three: there the file keeps its own.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tags {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub year: u32,
    pub track: u32,
    pub album_artist: String,
    pub disc: u32,
    pub isrc: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Field {
    Title,
    Artist,
    Album,
    Year,
    Track,
    AlbumArtist,
    Disc,
    Isrc,
}

/// New values. An empty one takes the field away.
type Changes = Vec<(Field, String)>;

/// The files whose tags are written here
pub const TAGGED: [&str; 7] = ["mp3", "flac", "m4a", "m4b", "ogg", "opus", "wav"];

/// Makes a copy of `from` with other tags at `to`, which must have the same ending. What is at `to`
/// after an error is of no use.
pub fn write_tags(from: &Path, to: &Path, tags: &Tags) -> Result<(), String> {
    let name = from.file_name().unwrap_or_default().to_string_lossy();
    let ending = from.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    let failed = |why: &dyn std::fmt::Display| format!("The tags could not be written: {why}");
    let open = || File::open(from).map_err(|why| failed(&why));
    let changes = changes(&read(open()?, &name)?, tags);
    {
        let mut file = BufReader::with_capacity(1 << 17, open()?);
        let mut out = BufWriter::with_capacity(1 << 17, File::create(to).map_err(|why| failed(&why))?);
        match ending.as_str() {
            "mp3" => id3::write(&mut file, &mut out, &changes),
            "wav" => riff::write(&mut file, &mut out, &changes),
            "flac" => vorbis::write_flac(&mut file, &mut out, &changes),
            "ogg" | "opus" => ogg::write(&mut file, &mut out, &changes),
            "m4a" | "m4b" => mp4::write(&mut file, &mut out, &changes),
            _ => Err(io::Error::other("this kind of file has none")),
        }.and_then(|()| out.flush()).map_err(|why| failed(&why))?;
    }
    let written = read(File::open(to).map_err(|why| failed(&why))?, &name)?;
    let right = (&written.title, &written.artist, &written.album, written.year, written.track) == (&tags.title, &tags.artist, &tags.album, tags.year, tags.track);
    if !right || sound(from, &ending) != sound(to, &ending) {
        return Err(failed(&"the result was not right, so the file stays as it was"));
    }
    Ok(())
}

fn changes(now: &Info, tags: &Tags) -> Changes {
    let number = |number: u32| if number > 0 { number.to_string() } else { String::new() };
    let mut all = Vec::new();
    for (field, old, new) in [(Field::Title, &now.title, &tags.title), (Field::Artist, &now.artist, &tags.artist), (Field::Album, &now.album, &tags.album),
        (Field::Year, &number(now.year), &number(tags.year)), (Field::Track, &number(now.track), &number(tags.track))] {
        if old != new {
            all.push((field, new.clone()));
        }
    }
    all.extend([(Field::AlbumArtist, tags.album_artist.clone()), (Field::Disc, number(tags.disc)), (Field::Isrc, tags.isrc.clone())].into_iter().filter(|(_, new)| !new.is_empty()));
    all
}

/// How many pieces of sound a file has, and a sum over them
fn sound(path: &Path, ending: &str) -> Option<(usize, u64)> {
    let mut hint = Hint::new();
    hint.with_extension(ending);
    let stream = MediaSourceStream::new(Box::new(File::open(path).ok()?), Default::default());
    let mut format = symphonia::default::get_probe().probe(&hint, stream, Default::default(), Default::default()).ok()?;
    let id = format.default_track(TrackType::Audio)?.id;
    let (mut count, mut sum) = (0, 0xcbf2_9ce4_8422_2325_u64);
    while let Ok(Some(packet)) = format.next_packet() {
        if packet.track_id == id {
            count += 1;
            for piece in packet.data.chunks(8) {
                let mut eight = [0; 8];
                eight[..piece.len()].copy_from_slice(piece);
                sum = (sum ^ u64::from_le_bytes(eight)).wrapping_mul(0x0100_0000_01b3).rotate_left(5);
            }
        }
    }
    Some((count, sum))
}

fn wrong(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why)
}

/// So many bytes, but never more than a file can hold: a damaged one can claim anything
fn take(file: &mut impl Read, length: u64) -> io::Result<Vec<u8>> {
    if length > 1 << 28 {
        return Err(wrong("the file is damaged"));
    }
    let mut bytes = Vec::new();
    file.take(length).read_to_end(&mut bytes)?;
    if bytes.len() as u64 == length { Ok(bytes) } else { Err(wrong("the file ends too early")) }
}

fn size_of(file: &mut impl Seek) -> io::Result<u64> {
    let at = file.stream_position()?;
    let size = file.seek(SeekFrom::End(0))?;
    file.seek(SeekFrom::Start(at))?;
    Ok(size)
}

/// "3/12" when it was "1/12" and becomes "3"
fn with_total(new: &str, old: Option<&str>) -> String {
    match old.and_then(|old| old.split_once('/')) {
        Some((_, total)) if !new.is_empty() => format!("{new}/{total}"),
        _ => new.into(),
    }
}

#[cfg(test)]
mod tests;
