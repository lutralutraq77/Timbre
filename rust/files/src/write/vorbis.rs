//! The comments that FLAC, Vorbis and Opus files share

use super::{take, with_total, wrong, Changes, Field};
use std::io::{self, Read, Seek, SeekFrom, Write};

pub struct Comments {
    vendor: Vec<u8>,
    all: Vec<Vec<u8>>,
}

impl Comments {
    pub fn new() -> Comments {
        Comments { vendor: b"Timbre".into(), all: Vec::new() }
    }

    /// Gives what comes after them too
    pub fn read(bytes: &[u8]) -> Option<(Comments, &[u8])> {
        fn piece<'a>(rest: &mut &'a [u8]) -> Option<&'a [u8]> {
            let size = u32::from_le_bytes(rest.get(..4)?.try_into().ok()?) as usize;
            let piece = rest.get(4..4usize.checked_add(size)?)?;
            *rest = &rest[4 + size..];
            Some(piece)
        }
        let mut rest = bytes;
        let vendor = piece(&mut rest)?.to_vec();
        let count = u32::from_le_bytes(rest.get(..4)?.try_into().ok()?);
        rest = &rest[4..];
        let mut all = Vec::new();
        for _ in 0..count {
            all.push(piece(&mut rest)?.to_vec());
        }
        Some((Comments { vendor, all }, rest))
    }

    pub fn change(&mut self, changes: &Changes) {
        for (field, new) in changes {
            let names: &[&str] = match field {
                Field::Title => &["TITLE"],
                Field::Artist => &["ARTIST"],
                Field::Album => &["ALBUM"],
                Field::Year => &["DATE", "YEAR"],
                Field::Track => &["TRACKNUMBER", "TRACK"],
                Field::AlbumArtist => &["ALBUMARTIST", "ALBUM ARTIST"],
                Field::Disc => &["DISCNUMBER"],
                Field::Isrc => &["ISRC"],
            };
            let is = |comment: &Vec<u8>| {
                let end = comment.iter().position(|letter| *letter == b'=').unwrap_or(comment.len());
                names.iter().any(|name| comment[..end].eq_ignore_ascii_case(name.as_bytes()))
            };
            let old = self.all.iter().find(|comment| is(comment)).map(|comment| String::from_utf8_lossy(comment).into_owned());
            let new = if matches!(field, Field::Track | Field::Disc) { with_total(new, old.as_deref()) } else { new.clone() };
            let place = self.all.iter().position(is).unwrap_or(self.all.len());
            self.all.retain(|comment| !is(comment));
            if !new.is_empty() {
                self.all.insert(place, format!("{}={new}", names[0]).into());
            }
        }
    }

    pub fn bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut put = |piece: &[u8]| {
            bytes.extend((piece.len() as u32).to_le_bytes());
            bytes.extend(piece);
        };
        put(&self.vendor);
        let mut rest = Vec::new();
        rest.extend((self.all.len() as u32).to_le_bytes());
        for comment in &self.all {
            rest.extend((comment.len() as u32).to_le_bytes());
            rest.extend(comment);
        }
        bytes.extend(rest);
        bytes
    }
}

pub fn write_flac(file: &mut (impl Read + Seek), out: &mut impl Write, changes: &Changes) -> io::Result<()> {
    const COMMENTS: u8 = 4;
    const ROOM: u8 = 1;
    // An MP3 tag in front doesn't belong there, but some have one
    let head = take(file, 10)?;
    if head.starts_with(b"ID3") {
        let size = head[6..].iter().fold(0, |sum, byte| sum << 7 | u64::from(byte & 127));
        out.write_all(&head)?;
        io::copy(&mut file.take(size), out)?;
    } else {
        file.seek(SeekFrom::Start(0))?;
    }
    if take(file, 4)? != b"fLaC" {
        return Err(wrong("it is no FLAC file"));
    }
    out.write_all(b"fLaC")?;
    let mut comments = Comments::new();
    let mut blocks = Vec::new();
    loop {
        let head = take(file, 4)?;
        let body = take(file, u64::from(u32::from_be_bytes([0, head[1], head[2], head[3]])))?;
        match head[0] & 127 {
            COMMENTS => comments = Comments::read(&body).ok_or(wrong("its tags are damaged"))?.0,
            ROOM => {}
            kind => blocks.push((kind, body)),
        }
        if head[0] & 128 != 0 {
            break;
        }
    }
    comments.change(changes);
    blocks.insert(1.min(blocks.len()), (COMMENTS, comments.bytes()));
    blocks.push((ROOM, vec![0; 1024]));
    let last = blocks.len() - 1;
    for (at, (kind, body)) in blocks.iter().enumerate() {
        if body.len() >= 1 << 24 {
            return Err(wrong("its tags would be too large"));
        }
        let size = (body.len() as u32).to_be_bytes();
        out.write_all(&[kind | if at == last { 128 } else { 0 }, size[1], size[2], size[3]])?;
        out.write_all(body)?;
    }
    io::copy(file, out).map(drop)
}
