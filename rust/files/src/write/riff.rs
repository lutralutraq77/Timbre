//! WAV files. Players look in one of two places, so both are written.

use super::{id3::Tag, size_of, take, wrong, Changes, Field};
use std::io::{self, Read, Seek, SeekFrom, Write};

fn put(all: &mut Vec<u8>, name: &[u8], body: &[u8]) {
    all.extend(name);
    all.extend((body.len() as u32).to_le_bytes());
    all.extend(body);
    if body.len() % 2 == 1 {
        all.push(0);
    }
}

/// The pieces of a list, each with its name
fn pieces(mut rest: &[u8]) -> Vec<(Vec<u8>, Vec<u8>)> {
    let mut all = Vec::new();
    while rest.len() >= 8 {
        let size = u32::from_le_bytes(rest[4..8].try_into().unwrap()) as usize;
        let Some(body) = rest.get(8..8 + size) else { break };
        all.push((rest[..4].to_vec(), body.to_vec()));
        rest = rest.get(8 + size + size % 2..).unwrap_or_default();
    }
    all
}

pub fn write(file: &mut (impl Read + Seek), out: &mut impl Write, changes: &Changes) -> io::Result<()> {
    let size = size_of(file)?;
    let head = take(file, 12)?;
    if !head.starts_with(b"RIFF") || &head[8..] != b"WAVE" {
        return Err(wrong("it is no WAV file"));
    }
    let (mut tag, mut info, mut keep) = (Tag::new(), Vec::new(), Vec::new());
    let mut at = 12;
    while at + 8 <= size {
        file.seek(SeekFrom::Start(at))?;
        let head = take(file, 8)?;
        // A recording that was cut off claims more than there is
        let length = u64::from(u32::from_le_bytes(head[4..].try_into().unwrap())).min(size - at - 8);
        let list = &head[..4] == b"LIST" && length >= 4 && length < 1 << 24;
        if head[..4].eq_ignore_ascii_case(b"id3 ") && length > 10 {
            tag = Tag::read(&take(file, length)?)?;
        } else if list && take(file, 4)? == b"INFO" {
            info = pieces(&take(file, length - 4)?);
        } else {
            keep.push((head[..4].to_vec(), at + 8, length));
        }
        at += 8 + length + length % 2;
    }
    tag.change(changes);
    for (field, new) in changes {
        let names: &[&[u8]] = match field {
            Field::Title => &[b"INAM"],
            Field::Artist => &[b"IART"],
            Field::Album => &[b"IPRD"],
            Field::Year => &[b"ICRD"],
            Field::Track => &[b"ITRK", b"IPRT"],
            _ => continue,
        };
        info.retain(|(name, _)| !names.contains(&&name[..]));
        if !new.is_empty() {
            info.push((names[0].into(), [new.as_bytes(), &[0]].concat()));
        }
    }
    let mut list = b"INFO".to_vec();
    info.iter().for_each(|(name, body)| put(&mut list, name, body));
    let mut end = Vec::new();
    put(&mut end, b"LIST", &list);
    put(&mut end, b"id3 ", &tag.bytes(0)?);

    let all = 4 + keep.iter().map(|(_, _, length)| 8 + length + length % 2).sum::<u64>() + end.len() as u64;
    let all = u32::try_from(all).map_err(|_| wrong("it is too large"))?;
    out.write_all(b"RIFF")?;
    out.write_all(&all.to_le_bytes())?;
    out.write_all(b"WAVE")?;
    for (name, at, length) in keep {
        out.write_all(&name)?;
        out.write_all(&(length as u32).to_le_bytes())?;
        file.seek(SeekFrom::Start(at))?;
        io::copy(&mut (&mut *file).take(length), out)?;
        out.write_all(&[0][..(length % 2) as usize])?;
    }
    out.write_all(&end)
}
