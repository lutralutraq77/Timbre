//! MP3 files: the tag at the beginning, in the version it has, and the old short one at the end

use super::{size_of, take, with_total, wrong, Changes, Field};
use std::io::{self, Read, Seek, SeekFrom, Write};

struct Frame {
    id: Vec<u8>,
    flags: [u8; 2],
    body: Vec<u8>,
}

pub struct Tag {
    version: u8,
    /// Version 4 says once more in its beginning that there are zeros in its frames
    stuffed: bool,
    frames: Vec<Frame>,
}

fn safe(bytes: &[u8]) -> usize {
    bytes.iter().fold(0, |sum, byte| sum << 7 | usize::from(byte & 127))
}
fn plain(bytes: &[u8]) -> usize {
    bytes.iter().fold(0, |sum, byte| sum << 8 | usize::from(*byte))
}

/// Zeros that were put in so that no player takes a tag for sound
fn without_stuffing(bytes: &[u8]) -> Vec<u8> {
    let mut last = 0;
    bytes.iter().copied().filter(|byte| { let keep = !(last == 0xff && *byte == 0); last = *byte; keep }).collect()
}

/// Also gives whether only zeros come after them
fn frames(mut rest: &[u8], version: u8, size: fn(&[u8]) -> usize) -> Option<(Vec<Frame>, bool)> {
    let (id, head) = if version == 2 { (3, 6) } else { (4, 10) };
    let mut all = Vec::new();
    while rest.len() > head && rest[0] != 0 {
        if !rest[..id].iter().all(|letter| letter.is_ascii_uppercase() || letter.is_ascii_digit()) {
            return None;
        }
        let end = head + if version == 2 { plain(&rest[3..6]) } else { size(&rest[4..8]) };
        let flags = if version == 2 { [0; 2] } else { [rest[8], rest[9]] };
        all.push(Frame { id: rest[..id].into(), flags, body: rest.get(head..end)?.into() });
        rest = &rest[end..];
    }
    Some((all, rest.iter().all(|byte| *byte == 0)))
}

impl Tag {
    pub fn new() -> Tag {
        Tag { version: 4, stuffed: false, frames: Vec::new() }
    }

    /// `bytes` begin with "ID3"
    pub fn read(bytes: &[u8]) -> io::Result<Tag> {
        let (version, flags) = (bytes[3], bytes[5]);
        if !(2..=4).contains(&version) {
            return Err(wrong("its tag is of an unknown version"));
        }
        let mut body = bytes[10..].to_vec();
        if flags & 0x80 != 0 && version < 4 {
            body = without_stuffing(&body);
        }
        let skip = match (flags & 0x40 != 0, version) {
            (true, 3) if body.len() >= 4 => 4 + plain(&body[..4]),
            (true, 4) if body.len() >= 4 => safe(&body[..4]),
            _ => 0,
        };
        let rest = body.get(skip..).ok_or(wrong("its tag is damaged"))?;
        // Some programs write version 4 with the sizes of version 3
        let sizes: &[fn(&[u8]) -> usize] = if version == 4 { &[safe, plain] } else { &[plain] };
        let mut found: Vec<_> = sizes.iter().filter_map(|size| frames(rest, version, *size)).collect();
        // Read with the wrong sizes, it stops in the middle of a frame
        let right = found.iter().position(|(_, to_the_end)| *to_the_end).unwrap_or(0);
        if found.is_empty() {
            return Err(wrong("its tag is damaged"));
        }
        Ok(Tag { version, stuffed: version == 4 && flags & 0x80 != 0, frames: found.swap_remove(right).0 })
    }

    fn text(&self, id: &[u8]) -> Option<String> {
        let body = &self.frames.iter().find(|frame| frame.id == id)?.body;
        // Only used for numbers, which are the same in every encoding but for zeros
        Some(body.get(1..)?.iter().filter(|byte| (32..127).contains(*byte)).map(|byte| char::from(*byte)).collect())
    }

    pub fn change(&mut self, changes: &Changes) {
        for (field, new) in changes {
            let ids: &[&[u8]] = match (field, self.version) {
                (Field::Title, 2) => &[b"TT2"],
                (Field::Artist, 2) => &[b"TP1"],
                (Field::Album, 2) => &[b"TAL"],
                (Field::Year, 2) => &[b"TYE"],
                (Field::Track, 2) => &[b"TRK"],
                (Field::AlbumArtist, 2) => &[b"TP2"],
                (Field::Disc, 2) => &[b"TPA"],
                (Field::Isrc, 2) => &[b"TRC"],
                (Field::Title, _) => &[b"TIT2"],
                (Field::Artist, _) => &[b"TPE1"],
                (Field::Album, _) => &[b"TALB"],
                (Field::Year, 3) => &[b"TYER", b"TDRC", b"TDAT"],
                (Field::Year, _) => &[b"TDRC", b"TYER", b"TDRL"],
                (Field::Track, _) => &[b"TRCK"],
                (Field::AlbumArtist, _) => &[b"TPE2"],
                (Field::Disc, _) => &[b"TPOS"],
                (Field::Isrc, _) => &[b"TSRC"],
            };
            let new = if matches!(field, Field::Track | Field::Disc) { with_total(new, self.text(ids[0]).as_deref()) } else { new.clone() };
            self.frames.retain(|frame| !ids.contains(&&frame.id[..]));
            if !new.is_empty() {
                let mut body = Vec::new();
                if new.is_ascii() {
                    body.push(0);
                    body.extend(new.bytes());
                } else if self.version == 4 {
                    body.push(3);
                    body.extend(new.bytes());
                } else {
                    body.extend([1, 0xff, 0xfe]);
                    body.extend(new.encode_utf16().flat_map(u16::to_le_bytes));
                }
                self.frames.insert(0, Frame { id: ids[0].into(), flags: [0; 2], body });
            }
        }
    }

    pub fn bytes(&self, room: usize) -> io::Result<Vec<u8>> {
        let four = |size: usize| [(size >> 21) as u8 & 127, (size >> 14) as u8 & 127, (size >> 7) as u8 & 127, size as u8 & 127];
        let mut body = Vec::new();
        for frame in &self.frames {
            body.extend(&frame.id);
            match self.version {
                2 => body.extend(&(frame.body.len() as u32).to_be_bytes()[1..]),
                3 => body.extend((frame.body.len() as u32).to_be_bytes()),
                _ => body.extend(four(frame.body.len())),
            }
            if self.version > 2 {
                body.extend(frame.flags);
            }
            body.extend(&frame.body);
        }
        // Room for the next change, as other programs leave it
        body.resize(body.len() + room, 0);
        if body.len() >= 1 << 28 {
            return Err(wrong("its tag would be too large"));
        }
        let mut all = vec![b'I', b'D', b'3', self.version, 0, if self.stuffed { 0x80 } else { 0 }];
        all.extend(four(body.len()));
        all.extend(body);
        Ok(all)
    }
}

/// The tag at this place, and what comes after it
fn at_start(file: &mut (impl Read + Seek)) -> io::Result<Option<Vec<u8>>> {
    let at = file.stream_position()?;
    let mut head = [0; 10];
    if file.read_exact(&mut head).is_err() || !head.starts_with(b"ID3") {
        file.seek(SeekFrom::Start(at))?;
        return Ok(None);
    }
    let mut all = head.to_vec();
    all.extend(take(file, safe(&head[6..]) as u64)?);
    if head[5] & 0x10 != 0 {
        take(file, 10)?; // the same as its beginning, once more
    }
    Ok(Some(all))
}

pub fn write(file: &mut (impl Read + Seek), out: &mut impl Write, changes: &Changes) -> io::Result<()> {
    let mut tag = match at_start(file)? {
        Some(bytes) => Tag::read(&bytes)?,
        None => Tag::new(),
    };
    tag.change(changes);
    out.write_all(&tag.bytes(1024)?)?;

    let (at, size) = (file.stream_position()?, size_of(file)?);
    let mut old = Vec::new();
    if size >= at + 128 {
        file.seek(SeekFrom::End(-128))?;
        old = take(file, 128)?;
        file.seek(SeekFrom::Start(at))?;
    }
    if !old.starts_with(b"TAG") {
        return io::copy(file, out).map(drop);
    }
    for (field, new) in changes {
        let place = match field {
            Field::Title => 3..33,
            Field::Artist => 33..63,
            Field::Album => 63..93,
            Field::Year => 93..97,
            Field::Track => {
                (old[125], old[126]) = (0, new.parse().unwrap_or(0));
                continue;
            }
            _ => continue,
        };
        let letters = new.chars().map(|letter| u8::try_from(u32::from(letter)).unwrap_or(b'?')).chain(std::iter::repeat(0));
        old[place].iter_mut().zip(letters).for_each(|(old, new)| *old = new);
    }
    io::copy(&mut file.take(size - at - 128), out)?;
    out.write_all(&old)
}
