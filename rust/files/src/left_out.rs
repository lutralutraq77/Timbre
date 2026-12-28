//! What symphonia 0.6.1 doesn't hand on: all tags of a WAV file, and the title of a WebM file. It
//! also refuses WebM files with chapters as FFmpeg writes them, so those are read here and hidden
//! from it.

use crate::Chapter;
use std::io::{ErrorKind, Read, Result, Seek, SeekFrom};

#[derive(Debug, Default)]
pub struct LeftOut {
    /// Names as FFmpeg gives them, and their texts
    pub tags: Vec<(&'static str, String)>,
    /// The end is not a number if the file doesn't say.
    pub chapters: Vec<Chapter>,
    /// The byte to change, so that symphonia doesn't recognize the chapters
    pub hide: Option<u64>,
}

pub fn read(file: &mut (impl Read + Seek)) -> Result<LeftOut> {
    let mut found = LeftOut::default();
    let mut head = [0; 12];
    file.rewind()?;
    file.read_exact(&mut head)?;
    match head {
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'A', b'V', b'E'] => wav(file, &mut found.tags)?,
        [0x1a, 0x45, 0xdf, 0xa3, ..] => {
            // What was found before a damaged place still counts
            let _ = webm(file, &mut found);
        }
        _ => {}
    }
    Ok(found)
}

fn wav(file: &mut (impl Read + Seek), found: &mut Vec<(&'static str, String)>) -> Result<()> {
    let end = file.seek(SeekFrom::End(0))?;
    let mut at = 12;
    // The tags can come before the sound or after it
    while at + 8 <= end {
        file.seek(SeekFrom::Start(at))?;
        let mut head = [0; 12];
        file.read_exact(&mut head[..8])?;
        let size = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as u64;
        if &head[..4] == b"LIST" && (4..1 << 20).contains(&size) && at + 8 + size <= end {
            let mut list = vec![0; size as usize];
            file.read_exact(&mut list)?;
            if list.starts_with(b"INFO") {
                info(&list[4..], found);
            }
        }
        at += 8 + size + size % 2;
    }
    Ok(())
}

fn info(mut list: &[u8], found: &mut Vec<(&'static str, String)>) {
    while let Some((head, rest)) = list.split_at_checked(8) {
        let size = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
        let Some(text) = rest.get(..size) else { return };
        let name = match &head[..4] {
            b"INAM" => Some("title"),
            b"IART" => Some("artist"),
            b"IPRD" => Some("album"),
            b"ICRD" => Some("date"),
            b"IGNR" => Some("genre"),
            b"IPRT" | b"ITRK" => Some("track"),
            b"ICMT" => Some("comment"),
            _ => None,
        };
        if let Some(name) = name {
            found.push((name, self::text(text)));
        }
        list = rest.get(size + size % 2..).unwrap_or_default();
    }
}

const SEGMENT: u64 = 0x18538067;
const INFO: u64 = 0x1549a966;
const TITLE: u64 = 0x7ba9;
const CHAPTERS: u64 = 0x1043a770;
const EDITION: u64 = 0x45b9;
const CHAPTER: u64 = 0xb6;
const START: u64 = 0x91;
const END: u64 = 0x92;
const DISPLAY: u64 = 0x80;
const NAME: u64 = 0x85;

fn webm(file: &mut (impl Read + Seek), found: &mut LeftOut) -> Result<()> {
    file.rewind()?;
    while let Some((name, size)) = element(file)? {
        match (name, size) {
            (SEGMENT | INFO, _) => {}
            (TITLE, Some(size @ 0..0x10000)) => found.tags.push(("title", text(&bytes(file, size)?))),
            (CHAPTERS, Some(size @ 0..0x1000000)) => {
                let list = bytes(file, size)?;
                let start = file.stream_position()? - size;
                // The name's last byte, before one to eight bytes of size
                found.hide = (1..=8).map(|length| start - length - 4).find(|at| name_at(file, *at).is_ok_and(|name| name == CHAPTERS)).map(|at| at + 3);
                file.seek(SeekFrom::Start(start + size))?;
                chapters(&list, 0, &mut found.chapters)?;
            }
            (_, Some(size)) => {
                file.seek(SeekFrom::Current(size.min(i64::MAX as u64) as i64))?;
            }
            (_, None) => break,
        }
    }
    Ok(())
}

fn chapters(mut list: &[u8], depth: usize, found: &mut Vec<Chapter>) -> Result<()> {
    // Chapters can hold chapters, but no real file goes this deep
    if depth > 8 {
        return Err(ErrorKind::InvalidData.into());
    }
    while let Some((name, Some(size))) = element(&mut list)? {
        let content = bytes(&mut list, size)?;
        match name {
            EDITION => chapters(&content, depth + 1, found)?,
            CHAPTER => {
                found.push(Chapter { title: String::new(), start: 0.0, end: f64::NAN });
                chapters(&content, depth + 1, found)?;
            }
            DISPLAY => chapters(&content, depth + 1, found)?,
            _ => {
                let Some(chapter) = found.last_mut() else { continue };
                let seconds = || content.iter().fold(0, |sum: u64, byte| sum << 8 | *byte as u64) as f64 / 1e9;
                match name {
                    START => chapter.start = seconds(),
                    END => chapter.end = seconds(),
                    // The first of its names, if it has several
                    NAME if chapter.title.is_empty() => chapter.title = text(&content),
                    _ => {}
                }
            }
        }
    }
    Ok(())
}

fn bytes(file: &mut impl Read, size: u64) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    if file.take(size).read_to_end(&mut bytes)? as u64 == size { Ok(bytes) } else { Err(ErrorKind::UnexpectedEof.into()) }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).trim_end_matches('\0').to_owned()
}

fn name_at(file: &mut (impl Read + Seek), at: u64) -> Result<u64> {
    file.seek(SeekFrom::Start(at))?;
    Ok(varying(file, true)?.map_or(0, |(name, _)| name))
}

/// The name and size of the next part. The size is None if the file doesn't say.
fn element(file: &mut impl Read) -> Result<Option<(u64, Option<u64>)>> {
    let Some((name, _)) = varying(file, true)? else { return Ok(None) };
    let Some((size, unknown)) = varying(file, false)? else { return Ok(None) };
    Ok(Some((name, (!unknown).then_some(size))))
}

/// A number whose first byte says how long it is, and whether it stands for "not known". None at the
/// end of the file.
fn varying(file: &mut impl Read, keep_mark: bool) -> Result<Option<(u64, bool)>> {
    let mut first = [0];
    if file.read(&mut first)? == 0 {
        return Ok(None);
    }
    let more = first[0].leading_zeros() as usize;
    if more > 7 {
        return Ok(None);
    }
    let mut rest = [0; 7];
    file.read_exact(&mut rest[..more])?;
    let start = if keep_mark { first[0] as u64 } else { first[0] as u64 & (0x7f >> more) };
    let number = rest[..more].iter().fold(start, |sum, byte| sum << 8 | *byte as u64);
    Ok(Some((number, number == (1 << (7 * (more + 1))) - 1)))
}
