//! Finds the chapters of an M4B or M4A file, and where its sound really begins and ends, which no
//! Rust package reads.
//!
//! There are two kinds. QuickTime's are a track of their own: each text in it is a title, and lasts
//! as long as its chapter. Nero's are a list (`chpl`) that only says where each chapter starts.
//! QuickTime's go first where a file has both, as in FFmpeg, which today's app uses.

use std::io::{Error, ErrorKind, Read, Result, Seek, SeekFrom};

#[derive(Clone, Debug, PartialEq)]
pub struct Chapter {
    /// Empty if it has no name
    pub title: String,
    /// In seconds
    pub start: f64,
    pub end: f64,
}

/// No real book has more, and a damaged file can't ask for all memory
const MOST_CHAPTERS: usize = 20_000;
/// The part of the file that describes it, without any sound
const MOST_BYTES: u64 = 256 << 20;

/// The chapters of an MP4 file, in order. None if it has none or isn't an MP4 file.
pub fn read(file: &mut (impl Read + Seek)) -> Result<Vec<Chapter>> {
    let Some(moov) = find_moov(file)? else { return Ok(Vec::new()) };
    let tracks: Vec<Track> = atoms(&moov).filter(|(kind, _)| kind == b"trak").filter_map(|(_, trak)| Track::read(trak)).collect();
    for number in tracks.iter().flat_map(|track| &track.chapters_in) {
        if let Some(track) = tracks.iter().find(|track| track.number == *number && track.is_text) {
            let chapters = track.texts(file)?;
            if !chapters.is_empty() {
                return Ok(chapters);
            }
        }
    }
    let seconds = child(&moov, b"mvhd").and_then(clock).map_or(0.0, |(scale, length)| length as f64 / scale as f64);
    Ok(path(&moov, &[b"udta", b"chpl"]).and_then(|list| nero(list, seconds)).unwrap_or_default())
}

/// Where the song begins and ends in the sound of an MP4 file, in seconds. Encoders put a little
/// silence before and after it, which would be heard between two songs that belong together.
pub fn edges(file: &mut (impl Read + Seek)) -> Result<Option<(f64, f64)>> {
    let Some(moov) = find_moov(file)? else { return Ok(None) };
    Ok(edges_in(&moov))
}

fn edges_in(moov: &[u8]) -> Option<(f64, f64)> {
    let is_sound = |trak: &&[u8]| path(trak, &[b"mdia", b"hdlr"]).and_then(|kind| kind.get(8..12)) == Some(b"soun");
    let trak = atoms(moov).filter(|(kind, _)| kind == b"trak").map(|(_, trak)| trak).find(is_sound)?;
    let (scale, _) = clock(path(trak, &[b"mdia", b"mdhd"])?)?;
    let (file_scale, _) = clock(child(moov, b"mvhd")?)?;
    let list = path(trak, &[b"edts", b"elst"])?;
    let wide = *list.first()? == 1;
    let size = if wide { 8 } else { 4 };
    let mut parts = list.get(8..)?.chunks_exact(size * 2 + 4).map(|row| Some((number(row, 0, size)?, number(row, size, size)?)));
    // One that begins at -1 is a pause
    let is_pause = |begin: u64| begin == if wide { u64::MAX } else { u32::MAX as u64 };
    let (length, begin) = parts.find_map(|part| part.filter(|(_, begin)| !is_pause(*begin)))?;
    // A file put together from several parts isn't a song with silence around it
    if parts.next().is_some() {
        return None;
    }
    let begin = begin as f64 / scale as f64;
    Some((begin, if length == 0 { f64::INFINITY } else { begin + length as f64 / file_scale as f64 }))
}

/// Walks over the outermost parts of the file, past the sound, to the one that describes it.
fn find_moov(file: &mut (impl Read + Seek)) -> Result<Option<Vec<u8>>> {
    let end = file.seek(SeekFrom::End(0))?;
    let mut at = 0;
    while at + 8 <= end {
        file.seek(SeekFrom::Start(at))?;
        let mut head = [0; 16];
        file.read_exact(&mut head[..8])?;
        let (mut size, mut start) = (u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as u64, 8);
        if at == 0 && &head[4..8] != b"ftyp" {
            return Ok(None);
        }
        if size == 1 && at + 16 <= end {
            file.read_exact(&mut head[8..])?;
            (size, start) = (number(&head, 8, 8).unwrap_or(0), 16);
        } else if size == 0 {
            size = end - at;
        }
        if size < start || size > end - at {
            return Err(Error::new(ErrorKind::InvalidData, "the file is damaged or not complete"));
        }
        if &head[4..8] == b"moov" {
            if size > MOST_BYTES {
                return Err(Error::new(ErrorKind::InvalidData, "the description in the file is too large"));
            }
            let mut moov = vec![0; (size - start) as usize];
            file.read_exact(&mut moov)?;
            return Ok(Some(moov));
        }
        at += size;
    }
    Ok(None)
}

/// The parts inside a part: their names and contents. Stops at the first that doesn't fit.
fn atoms(mut data: &[u8]) -> impl Iterator<Item = (&[u8], &[u8])> {
    std::iter::from_fn(move || {
        let (mut size, mut start) = (number(data, 0, 4)?, 8);
        let kind = data.get(4..8)?;
        if size == 1 {
            (size, start) = (number(data, 8, 8)?, 16);
        } else if size == 0 {
            size = data.len() as u64;
        }
        let content = data.get(start..usize::try_from(size).ok()?)?;
        data = &data[size as usize..];
        Some((kind, content))
    })
}

fn child<'a>(data: &'a [u8], name: &[u8; 4]) -> Option<&'a [u8]> {
    atoms(data).find(|(kind, _)| kind == name).map(|(_, content)| content)
}

fn path<'a>(data: &'a [u8], names: &[&[u8; 4]]) -> Option<&'a [u8]> {
    names.iter().try_fold(data, |data, name| child(data, name))
}

/// A whole number of `size` bytes, the largest digit first
fn number(data: &[u8], at: usize, size: usize) -> Option<u64> {
    Some(data.get(at..at.checked_add(size)?)?.iter().fold(0, |sum, byte| sum << 8 | *byte as u64))
}

/// Ticks per second and the length in ticks, from `mvhd` or `mdhd`
fn clock(head: &[u8]) -> Option<(u64, u64)> {
    let (scale, length) = match head.first()? {
        1 => (number(head, 20, 4)?, number(head, 24, 8)?),
        _ => (number(head, 12, 4)?, number(head, 16, 4)?),
    };
    (scale > 0).then_some((scale, length))
}

struct Track<'a> {
    number: u64,
    /// Chapters can have pictures too, in a track of their own
    is_text: bool,
    /// Numbers of the tracks that hold this one's chapters
    chapters_in: Vec<u64>,
    /// Ticks per second
    scale: u64,
    /// Where its pieces are in the file, and how long each lasts
    table: &'a [u8],
}

impl<'a> Track<'a> {
    fn read(trak: &'a [u8]) -> Option<Track<'a>> {
        let head = child(trak, b"tkhd")?;
        let number_at = if *head.first()? == 1 { 20 } else { 12 };
        let chapters_in = path(trak, &[b"tref", b"chap"]).unwrap_or_default();
        Some(Track {
            number: number(head, number_at, 4)?,
            is_text: matches!(path(trak, &[b"mdia", b"hdlr"]).and_then(|kind| kind.get(8..12)), Some(b"text" | b"sbtl")),
            chapters_in: chapters_in.as_chunks::<4>().0.iter().map(|entry| u32::from_be_bytes(*entry) as u64).collect(),
            scale: path(trak, &[b"mdia", b"mdhd"]).and_then(clock)?.0,
            table: path(trak, &[b"mdia", b"minf", b"stbl"])?,
        })
    }

    /// Rows of a table: a version, their count, and then the rows of `size` bytes each
    fn rows(&self, name: &[u8; 4], size: usize) -> impl Iterator<Item = &'a [u8]> {
        let table = child(self.table, name).unwrap_or_default();
        let count = number(table, 4, 4).unwrap_or(0) as usize;
        table.get(8..).unwrap_or_default().chunks_exact(size).take(count)
    }

    /// Where each piece begins in the file, and its size
    fn pieces(&self) -> Option<Vec<(u64, u64)>> {
        let table = child(self.table, b"stsz")?;
        let (same, count) = (number(table, 4, 4)?, (number(table, 8, 4)? as usize).min(MOST_CHAPTERS));
        let size = |piece: usize| if same > 0 { Some(same) } else { number(table, 12 + piece * 4, 4) };
        let places: Vec<u64> = match child(self.table, b"co64") {
            Some(_) => self.rows(b"co64", 8).filter_map(|row| number(row, 0, 8)).collect(),
            None => self.rows(b"stco", 4).filter_map(|row| number(row, 0, 4)).collect(),
        };
        // From which group on there are how many pieces in each
        let groups: Vec<(u64, u64)> = self.rows(b"stsc", 12).filter_map(|row| Some((number(row, 0, 4)?, number(row, 4, 4)?))).collect();
        let mut pieces = Vec::new();
        for (index, place) in places.into_iter().enumerate() {
            let in_group = groups.iter().rev().find(|(first, _)| *first <= index as u64 + 1)?.1;
            let mut at = place;
            for _ in 0..in_group {
                if pieces.len() == count {
                    return Some(pieces);
                }
                let size = size(pieces.len())?;
                pieces.push((at, size));
                at = at.checked_add(size)?;
            }
        }
        Some(pieces)
    }

    fn texts(&self, file: &mut (impl Read + Seek)) -> Result<Vec<Chapter>> {
        let mut lengths = self.rows(b"stts", 8).flat_map(|row| {
            let count = number(row, 0, 4).unwrap_or(0) as usize;
            std::iter::repeat_n(number(row, 4, 4).unwrap_or(0), count.min(MOST_CHAPTERS))
        });
        let (mut chapters, mut ticks) = (Vec::new(), 0);
        for (place, size) in self.pieces().unwrap_or_default() {
            let Some(length) = lengths.next() else { break };
            let mut text = vec![0; size.min(64 << 10) as usize];
            file.seek(SeekFrom::Start(place))?;
            file.read_exact(&mut text)?;
            let seconds = |ticks: u64| ticks as f64 / self.scale as f64;
            chapters.push(Chapter { title: title(&text), start: seconds(ticks), end: seconds(ticks + length) });
            ticks += length;
        }
        Ok(chapters)
    }
}

/// A text begins with its length, and may say that it is UTF-16.
fn title(piece: &[u8]) -> String {
    let length = number(piece, 0, 2).unwrap_or(0) as usize;
    let text = piece.get(2..).unwrap_or_default();
    let text = &text[..length.min(text.len())];
    let wide = |from: fn([u8; 2]) -> u16| {
        let letters: Vec<u16> = text[2..].as_chunks::<2>().0.iter().map(|pair| from(*pair)).collect();
        String::from_utf16_lossy(&letters)
    };
    let title = match text {
        [0xfe, 0xff, ..] => wide(u16::from_be_bytes),
        [0xff, 0xfe, ..] => wide(u16::from_le_bytes),
        _ => String::from_utf8_lossy(text).into_owned(),
    };
    title.trim_matches('\0').to_owned()
}

/// Nero's list. A chapter ends where the next one starts, the last one with the file.
fn nero(list: &[u8], file_ends: f64) -> Option<Vec<Chapter>> {
    // Version 1 has four bytes more before the count
    let mut at = if *list.first()? == 0 { 4 } else { 8 };
    let count = number(list, at, 1)?;
    at += 1;
    let mut chapters: Vec<Chapter> = Vec::new();
    for _ in 0..count {
        let start = number(list, at, 8)? as f64 / 10_000_000.0;
        let length = number(list, at + 8, 1)? as usize;
        let title = String::from_utf8_lossy(list.get(at + 9..at + 9 + length)?).into_owned();
        at += 9 + length;
        if let Some(last) = chapters.last_mut() {
            last.end = start;
        }
        chapters.push(Chapter { title, start, end: file_ends });
    }
    Some(chapters)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn atom(name: &[u8; 4], content: &[u8]) -> Vec<u8> {
        [&(content.len() as u32 + 8).to_be_bytes()[..], name, content].concat()
    }

    /// Ten minutes long, with Nero's list
    fn nero_file(list: &[u8]) -> Vec<u8> {
        let mvhd = [&[0; 12][..], &1000u32.to_be_bytes(), &600_000u32.to_be_bytes(), &[0; 80]].concat();
        let moov = [atom(b"mvhd", &mvhd), atom(b"udta", &atom(b"chpl", list))].concat();
        [atom(b"ftyp", b"M4B "), atom(b"mdat", b"sound"), atom(b"moov", &moov)].concat()
    }

    fn nero_entry(seconds: u64, title: &str) -> Vec<u8> {
        [&(seconds * 10_000_000).to_be_bytes()[..], &[title.len() as u8], title.as_bytes()].concat()
    }

    #[test]
    fn neros_chapters_end_where_the_next_begins() {
        let list = [&[1, 0, 0, 0, 0, 0, 0, 0, 2][..], &nero_entry(0, "Één"), &nero_entry(90, "Two")].concat();
        let chapters = read(&mut Cursor::new(nero_file(&list))).unwrap();
        assert_eq!(chapters, [Chapter { title: "Één".into(), start: 0.0, end: 90.0 }, Chapter { title: "Two".into(), start: 90.0, end: 600.0 }]);
    }

    #[test]
    fn titles_can_be_utf_16() {
        assert_eq!(title(&[0, 6, 0xfe, 0xff, 0, b'H', 0, 0xe9]), "Hé");
        assert_eq!(title(&[0, 6, 0xff, 0xfe, b'H', 0, 0xe9, 0]), "Hé");
        assert_eq!(title(&[0, 2, b'H', b'i', 0, 0, 0, 12, b'e', b'n', b'c', b'd']), "Hi");
        assert_eq!(title(&[]), "");
    }

    #[test]
    fn a_file_that_is_cut_off_or_no_mp4_does_no_harm() {
        let list = [&[1, 0, 0, 0, 0, 0, 0, 0, 2][..], &nero_entry(0, "One"), &nero_entry(90, "Two")].concat();
        let whole = nero_file(&list);
        for end in 0..whole.len() {
            // An error or no chapters, but never a wrong one
            assert!(read(&mut Cursor::new(&whole[..end])).unwrap_or_default().is_empty(), "cut off at {end}");
        }
        assert!(read(&mut Cursor::new(b"ID3 and then an MP3 file")).unwrap().is_empty());
    }
}
