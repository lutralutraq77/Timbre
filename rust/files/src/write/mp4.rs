//! M4A and M4B files: boxes in boxes. The one with the tags may push the sound along, and then the
//! places written down for the sound move too.

use super::{size_of, take, wrong, Changes, Field};
use std::io::{self, Read, Seek, SeekFrom, Write};

/// A box and what is in it
type Part = ([u8; 4], Vec<u8>);

fn parts(mut rest: &[u8]) -> io::Result<Vec<Part>> {
    let mut all = Vec::new();
    // Four zeros can end a list
    while rest.len() >= 8 {
        let (size, head) = match u32::from_be_bytes(rest[..4].try_into().unwrap()) {
            0 => (rest.len(), 8),
            1 if rest.len() >= 16 => (u64::from_be_bytes(rest[8..16].try_into().unwrap()) as usize, 16),
            size => (size as usize, 8),
        };
        let body = rest.get(head..size).ok_or(wrong("the file is damaged"))?;
        all.push((rest[4..8].try_into().unwrap(), body.to_vec()));
        rest = &rest[size..];
    }
    Ok(all)
}

fn put(all: &mut Vec<u8>, name: &[u8; 4], body: &[u8]) {
    all.extend((body.len() as u32 + 8).to_be_bytes());
    all.extend(name);
    all.extend(body);
}

fn bytes(parts: &[Part]) -> Vec<u8> {
    let mut all = Vec::new();
    parts.iter().for_each(|(name, body)| put(&mut all, name, body));
    all
}

/// Changes what is in the box with this name, and makes one if there is none
fn within(parts: &mut Vec<Part>, name: &[u8; 4], change: impl FnOnce(&[u8]) -> io::Result<Vec<u8>>) -> io::Result<()> {
    let at = parts.iter().position(|(has, _)| has == name).unwrap_or_else(|| {
        parts.push((*name, Vec::new()));
        parts.len() - 1
    });
    parts[at].1 = change(&parts[at].1)?;
    Ok(())
}

fn change_list(list: &[u8], changes: &Changes) -> io::Result<Vec<u8>> {
    const FREE: &[u8; 4] = b"----";
    let mut list = parts(list)?;
    for (field, new) in changes {
        let is_isrc = |(name, body): &Part| name == FREE && parts(body).is_ok_and(|inside| inside.iter().any(|(name, body)| name == b"name" && body.get(4..).is_some_and(|text| text.eq_ignore_ascii_case(b"ISRC"))));
        let name: &[u8; 4] = match field {
            Field::Title => b"\xa9nam",
            Field::Artist => b"\xa9ART",
            Field::Album => b"\xa9alb",
            Field::Year => b"\xa9day",
            Field::Track => b"trkn",
            Field::AlbumArtist => b"aART",
            Field::Disc => b"disk",
            Field::Isrc => FREE,
        };
        let is = |part: &Part| if *field == Field::Isrc { is_isrc(part) } else { part.0 == *name };
        let place = list.iter().position(is).unwrap_or(list.len());
        // The number of all tracks comes after that of this one: name and size, kind, language, two zeros, two each
        let total = list.get(place).and_then(|(_, body)| Some([*body.get(20)?, *body.get(21)?])).unwrap_or_default();
        list.retain(|part| !is(part));
        if new.is_empty() {
            continue;
        }
        let number = new.parse::<u16>().unwrap_or(0).to_be_bytes();
        let (kind, value) = match field {
            Field::Track => (0, [&[0, 0], &number[..], &total, &[0, 0]].concat()),
            Field::Disc => (0, [&[0, 0], &number[..], &total].concat()),
            _ => (1u32, new.as_bytes().to_vec()),
        };
        let mut body = Vec::new();
        if *field == Field::Isrc {
            put(&mut body, b"mean", b"\0\0\0\0com.apple.iTunes");
            put(&mut body, b"name", b"\0\0\0\0ISRC");
        }
        put(&mut body, b"data", &[&kind.to_be_bytes()[..], &[0; 4], &value].concat());
        list.insert(place, (*name, body));
    }
    Ok(bytes(&list))
}

fn change_meta(meta: &[u8], changes: &Changes) -> io::Result<Vec<u8>> {
    if meta.is_empty() {
        let mut inside = Vec::new();
        put(&mut inside, b"hdlr", b"\0\0\0\0\0\0\0\0mdirappl\0\0\0\0\0\0\0\0\0");
        put(&mut inside, b"ilst", &change_list(&[], changes)?);
        return Ok([&[0; 4], &inside[..]].concat());
    }
    // QuickTime's has no version in front
    let front = if meta.get(4..8) == Some(b"hdlr") { 0 } else { 4 };
    let mut inside = parts(meta.get(front..).unwrap_or_default())?;
    within(&mut inside, b"ilst", |list| change_list(list, changes))?;
    // Room that was left in there is given back
    inside.retain(|(name, _)| name != b"free");
    Ok([&meta[..front], &bytes(&inside)].concat())
}

/// Moves the places of the sound that is behind `after`
fn shift(moov: &[u8], after: u64, by: i64) -> io::Result<Vec<u8>> {
    let mut all = parts(moov)?;
    for (name, body) in &mut all {
        match &*name {
            b"trak" | b"mdia" | b"minf" | b"stbl" => *body = shift(body, after, by)?,
            b"stco" => for place in body.get_mut(8..).unwrap_or_default().chunks_exact_mut(4) {
                let old = u64::from(u32::from_be_bytes((&*place).try_into().unwrap()));
                if old >= after {
                    let new = u32::try_from(old as i64 + by).map_err(|_| wrong("it is too large"))?;
                    place.copy_from_slice(&new.to_be_bytes());
                }
            },
            b"co64" => for place in body.get_mut(8..).unwrap_or_default().chunks_exact_mut(8) {
                let old = u64::from_be_bytes((&*place).try_into().unwrap());
                if old >= after {
                    place.copy_from_slice(&old.wrapping_add_signed(by).to_be_bytes());
                }
            },
            _ => {}
        }
    }
    Ok(bytes(&all))
}

pub fn write(file: &mut (impl Read + Seek), out: &mut impl Write, changes: &Changes) -> io::Result<()> {
    let size = size_of(file)?;
    // The boxes of the file itself: name, place and size
    let (mut boxes, mut at) = (Vec::new(), 0);
    while at + 8 <= size {
        file.seek(SeekFrom::Start(at))?;
        let head = take(file, 8)?;
        let length = match u32::from_be_bytes(head[..4].try_into().unwrap()) {
            0 => size - at,
            1 => u64::from_be_bytes(take(file, 8)?.try_into().unwrap()),
            length => u64::from(length),
        };
        if length < 8 || length > size - at {
            return Err(wrong("the file is damaged"));
        }
        boxes.push((<[u8; 4]>::try_from(&head[4..]).unwrap(), at, length));
        at += length;
    }
    let (_, start, length) = *boxes.iter().find(|(name, ..)| name == b"moov").ok_or(wrong("the file is damaged"))?;
    file.seek(SeekFrom::Start(start + 8))?;
    let old = take(file, length - 8)?;
    let mut moov = parts(&old)?;
    within(&mut moov, b"udta", |udta| {
        let mut udta = parts(udta)?;
        within(&mut udta, b"meta", |meta| change_meta(meta, changes))?;
        Ok(bytes(&udta))
    })?;
    let new = bytes(&moov);
    let by = new.len() as i64 - old.len() as i64;
    let new = shift(&new, start + length, by)?;
    for (name, at, length) in boxes {
        if at == start {
            let mut moov = Vec::new();
            put(&mut moov, b"moov", &new);
            out.write_all(&moov)?;
        } else if &name != b"mfra" {
            // That one is a list of places in the file, for faster seeking. It would be wrong now.
            file.seek(SeekFrom::Start(at))?;
            io::copy(&mut (&mut *file).take(length), out)?;
        }
    }
    Ok(())
}
