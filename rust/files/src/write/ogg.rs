//! Vorbis and Opus files: pages with a number and a checksum each

use super::{take, vorbis::Comments, wrong, Changes};
use std::io::{self, Read, Seek, Write};

struct Page {
    /// All 27 bytes: flags at 5, time at 6, stream at 14, number at 18, checksum at 22
    head: Vec<u8>,
    sizes: Vec<u8>,
    body: Vec<u8>,
}

fn checksum(parts: [&[u8]; 3]) -> u32 {
    static TABLE: [u32; 256] = {
        let mut table = [0; 256];
        let mut at = 0;
        while at < 256 {
            let mut sum = (at as u32) << 24;
            let mut bit = 0;
            while bit < 8 {
                sum = if sum & 0x8000_0000 != 0 { sum << 1 ^ 0x04c1_1db7 } else { sum << 1 };
                bit += 1;
            }
            table[at] = sum;
            at += 1;
        }
        table
    };
    parts.into_iter().flatten().fold(0, |sum, byte| sum << 8 ^ TABLE[((sum >> 24) as u8 ^ byte) as usize])
}

impl Page {
    fn read(file: &mut impl Read) -> io::Result<Option<Page>> {
        let mut head = Vec::new();
        file.take(27).read_to_end(&mut head)?;
        if head.is_empty() {
            return Ok(None);
        }
        if head.len() < 27 || !head.starts_with(b"OggS") {
            return Err(wrong("the file is damaged"));
        }
        let sizes = take(file, u64::from(head[26]))?;
        let body = take(file, sizes.iter().map(|size| u64::from(*size)).sum())?;
        Ok(Some(Page { head, sizes, body }))
    }
    fn stream(&self) -> &[u8] {
        &self.head[14..18]
    }
    fn number(&self) -> u32 {
        u32::from_le_bytes(self.head[18..22].try_into().unwrap())
    }
    fn write(&mut self, number: u32, out: &mut impl Write) -> io::Result<()> {
        self.head[18..22].copy_from_slice(&number.to_le_bytes());
        self.head[22..26].fill(0);
        let sum = checksum([&self.head, &self.sizes, &self.body]);
        self.head[22..26].copy_from_slice(&sum.to_le_bytes());
        [&self.head, &self.sizes, &self.body].into_iter().try_for_each(|part| out.write_all(part))
    }
}

pub fn write(file: &mut (impl Read + Seek), out: &mut impl Write, changes: &Changes) -> io::Result<()> {
    let mut first = Page::read(file)?.ok_or(wrong("the file is empty"))?;
    // How a stream begins, how its comments begin, and how many packets come before the sound, after the first
    let (start, count): (&[u8], usize) = match &first.body {
        body if body.starts_with(b"OpusHead") => (b"OpusTags", 1),
        body if body.starts_with(b"\x01vorbis") => (b"\x03vorbis", 2),
        _ => return Err(wrong("this kind of Ogg file can't be changed")),
    };
    let stream = first.stream().to_vec();
    let (mut packets, mut open, mut last) = (Vec::new(), Vec::new(), 0);
    while packets.len() < count {
        let page = Page::read(file)?.filter(|page| page.stream() == stream).ok_or(wrong("the file is damaged"))?;
        let mut at = 0;
        for size in &page.sizes {
            open.extend(&page.body[at..at + usize::from(*size)]);
            at += usize::from(*size);
            if *size < 255 {
                packets.push(std::mem::take(&mut open));
            }
        }
        last = page.number();
    }
    // The sound begins on a page of its own
    if packets.len() > count || !open.is_empty() || !packets[0].starts_with(start) {
        return Err(wrong("the file is damaged"));
    }
    let (mut comments, rest) = Comments::read(&packets[0][start.len()..]).ok_or(wrong("its tags are damaged"))?;
    comments.change(changes);
    packets[0] = [start, &comments.bytes(), rest].concat();

    first.write(0, out)?;
    let sizes: Vec<u8> = packets.iter().flat_map(|packet| std::iter::repeat_n(255, packet.len() / 255).chain([(packet.len() % 255) as u8])).collect();
    let body = packets.concat();
    let (mut at, mut number, mut goes_on) = (0, 0, false);
    for sizes in sizes.chunks(255) {
        number += 1;
        let end = at + sizes.iter().map(|size| usize::from(*size)).sum::<usize>();
        let mut head = first.head.clone();
        head[5] = goes_on as u8;
        // No packet ends on a page that is full of one: then it has no time
        let ends = sizes.iter().any(|size| *size < 255);
        head[6..14].fill(if ends { 0 } else { 255 });
        head[26] = sizes.len() as u8;
        Page { head, sizes: sizes.into(), body: body[at..end].into() }.write(number, out)?;
        goes_on = sizes.last() == Some(&255);
        at = end;
    }
    while let Some(mut page) = Page::read(file)? {
        let old = page.number();
        let new = if page.stream() == stream { old.wrapping_sub(last).wrapping_add(number) } else { old };
        page.write(new, out)?;
    }
    Ok(())
}
