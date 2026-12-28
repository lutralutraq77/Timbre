//! Writes a ZIP file from start to end, without going back, so it can go anywhere. Music doesn't get
//! smaller by packing it, so it is stored as it is.

use std::io::{self, Read, Write};
use std::time::{SystemTime, UNIX_EPOCH};

/// Says that the number is in the longer fields
const ELSEWHERE: u32 = u32::MAX;

struct Entry {
    name: String,
    sum: u32,
    size: u64,
    place: u64,
    time: [u8; 4],
}

pub struct Zip<W: Write> {
    out: W,
    place: u64,
    entries: Vec<Entry>,
    /// From here on, a size or place needs the longer fields
    long: u64,
}

fn field(to: &mut Vec<u8>, numbers: &[u16]) {
    numbers.iter().for_each(|number| to.extend(number.to_le_bytes()));
}

impl<W: Write> Zip<W> {
    pub fn new(out: W) -> Zip<W> {
        Zip { out, place: 0, entries: Vec::new(), long: ELSEWHERE as u64 }
    }

    fn short(&self, number: u64) -> [u8; 4] {
        if number >= self.long { ELSEWHERE } else { number as u32 }.to_le_bytes()
    }

    fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.place += bytes.len() as u64;
        self.out.write_all(bytes)
    }

    /// The size and the sum come before the file, so it must have been read already.
    pub fn add(&mut self, name: String, size: u64, sum: u32, file: &mut impl Read) -> io::Result<()> {
        let entry = Entry { name, sum, size, place: self.place, time: now() };
        let long = size >= self.long;
        let mut head = b"PK\x03\x04".to_vec();
        // Names are UTF-8
        field(&mut head, &[if long { 45 } else { 20 }, 0x0800, 0]);
        head.extend(entry.time);
        head.extend(sum.to_le_bytes());
        head.extend(self.short(size));
        head.extend(self.short(size));
        field(&mut head, &[entry.name.len() as u16, if long { 20 } else { 0 }]);
        head.extend(entry.name.as_bytes());
        if long {
            field(&mut head, &[1, 16]);
            head.extend(size.to_le_bytes());
            head.extend(size.to_le_bytes());
        }
        self.write(&head)?;

        let mut buffer = vec![0; 1 << 18];
        let (mut left, mut check) = (size, Sum::default());
        while left > 0 {
            let most = buffer.len().min(left.try_into().unwrap_or(usize::MAX));
            let read = file.read(&mut buffer[..most])?;
            if read == 0 {
                break;
            }
            check.add(&buffer[..read]);
            self.write(&buffer[..read])?;
            left -= read as u64;
        }
        if left > 0 || check.get() != sum {
            return Err(io::Error::other("the file changed while it was being saved"));
        }
        self.entries.push(entry);
        Ok(())
    }

    pub fn finish(mut self) -> io::Result<W> {
        let start = self.place;
        let entries = std::mem::take(&mut self.entries);
        for entry in &entries {
            let mut long = Vec::new();
            if entry.size >= self.long {
                long.extend([entry.size.to_le_bytes(), entry.size.to_le_bytes()].concat());
            }
            if entry.place >= self.long {
                long.extend(entry.place.to_le_bytes());
            }
            let version = if long.is_empty() { 20 } else { 45 };
            let mut head = b"PK\x01\x02".to_vec();
            field(&mut head, &[version, version, 0x0800, 0]);
            head.extend(entry.time);
            head.extend(entry.sum.to_le_bytes());
            head.extend(self.short(entry.size));
            head.extend(self.short(entry.size));
            field(&mut head, &[entry.name.len() as u16, if long.is_empty() { 0 } else { long.len() as u16 + 4 }, 0, 0, 0, 0, 0]);
            head.extend(self.short(entry.place));
            head.extend(entry.name.as_bytes());
            if !long.is_empty() {
                field(&mut head, &[1, long.len() as u16]);
                head.extend(long);
            }
            self.write(&head)?;
        }

        let (end, count) = (self.place, entries.len() as u64);
        let mut tail = Vec::new();
        if count >= u16::MAX as u64 || end >= self.long {
            tail.extend(b"PK\x06\x06");
            tail.extend(44u64.to_le_bytes());
            field(&mut tail, &[45, 45, 0, 0, 0, 0]);
            for number in [count, count, end - start, start] {
                tail.extend(number.to_le_bytes());
            }
            tail.extend(b"PK\x06\x07\0\0\0\0");
            tail.extend(end.to_le_bytes());
            tail.extend(1u32.to_le_bytes());
        }
        tail.extend(b"PK\x05\x06");
        let count = count.min(u16::MAX as u64) as u16;
        field(&mut tail, &[0, 0, count, count]);
        tail.extend(self.short(end - start));
        tail.extend(self.short(start));
        field(&mut tail, &[0]);
        self.write(&tail)?;
        self.out.flush()?;
        Ok(self.out)
    }
}

/// The time and date as ZIP writes them, in UTC
fn now() -> [u8; 4] {
    let seconds = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    stamp(seconds)
}

fn stamp(seconds: u64) -> [u8; 4] {
    // Counts years from March, so that the leap day comes last
    let days = seconds / 86400 + 719468;
    let (era, day) = (days / 146097, days % 146097);
    let year = (day - day / 1460 + day / 36524 - day / 146096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let date = day - (153 * month + 2) / 5 + 1;
    let (year, month) = (era * 400 + year + (month >= 10) as u64, if month < 10 { month + 3 } else { month - 9 });
    let date = year.saturating_sub(1980).min(127) << 9 | month << 5 | date;
    let time = (seconds / 3600 % 24) << 11 | (seconds / 60 % 60) << 5 | (seconds % 60 / 2);
    ((date << 16 | time) as u32).to_le_bytes()
}

/// The checksum of a ZIP file
#[derive(Default)]
pub struct Sum(u32);

impl Sum {
    pub fn add(&mut self, bytes: &[u8]) {
        // Eight bytes at a time, because a library can hold many gigabytes
        const TABLES: [[u32; 256]; 8] = {
            let mut tables = [[0; 256]; 8];
            let mut n = 0;
            while n < 256 {
                let mut sum = n as u32;
                let mut bit = 0;
                while bit < 8 {
                    sum = if sum & 1 == 1 { sum >> 1 ^ 0xedb8_8320 } else { sum >> 1 };
                    bit += 1;
                }
                tables[0][n] = sum;
                n += 1;
            }
            let mut table = 1;
            while table < 8 {
                let mut n = 0;
                while n < 256 {
                    let before = tables[table - 1][n];
                    tables[table][n] = before >> 8 ^ tables[0][before as usize & 255];
                    n += 1;
                }
                table += 1;
            }
            tables
        };
        let mut sum = !self.0;
        let (eights, rest) = bytes.as_chunks::<8>();
        for eight in eights {
            let all = u64::from_le_bytes(*eight) ^ sum as u64;
            sum = (0..8).fold(0, |new, n| new ^ TABLES[7 - n][(all >> (8 * n)) as usize & 255]);
        }
        for byte in rest {
            sum = sum >> 8 ^ TABLES[0][(sum as usize ^ *byte as usize) & 255];
        }
        self.0 = !sum;
    }

    pub fn get(&self) -> u32 {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// More than 4 GB would take too long here, so this counts 100 bytes as much. A real one was
    /// checked by hand in December 2026.
    #[test]
    fn large_files_get_the_longer_fields() {
        let mut zip = Zip { long: 100, ..Zip::new(Vec::new()) };
        for (name, size) in [("small", 10), ("large", 5000), ("behind", 20)] {
            let content = vec![b'x'; size];
            let mut sum = Sum::default();
            sum.add(&content);
            zip.add(name.into(), size as u64, sum.get(), &mut content.as_slice()).unwrap();
        }
        let path = std::env::temp_dir().join(format!("timbre-zip-{}.zip", std::process::id()));
        let bytes = zip.finish().unwrap();
        assert!(bytes.windows(4).any(|part| part == b"PK\x06\x06"));
        std::fs::write(&path, bytes).unwrap();
        let script = "import sys,zipfile\nz=zipfile.ZipFile(sys.argv[1])\nassert z.testzip() is None\nprint([(i.filename, i.file_size) for i in z.infolist()])";
        let python = std::process::Command::new("python3").args(["-I", "-c", script]).arg(&path).output().unwrap();
        let unzip = std::process::Command::new("unzip").arg("-tq").arg(&path).output().unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(String::from_utf8_lossy(&python.stdout).trim(), "[('small', 10), ('large', 5000), ('behind', 20)]", "{}", String::from_utf8_lossy(&python.stderr));
        assert!(unzip.status.success(), "{}", String::from_utf8_lossy(&unzip.stdout));
    }

    #[test]
    fn known_sums_and_dates() {
        let mut sum = Sum::default();
        sum.add(b"1234");
        sum.add(b"56789");
        assert_eq!(sum.get(), 0xcbf4_3926);
        let date = |seconds| {
            let stamp = u32::from_le_bytes(stamp(seconds));
            [stamp >> 25, stamp >> 21 & 15, stamp >> 16 & 31, stamp >> 11 & 31, stamp >> 5 & 63, stamp & 31].map(|part| part as i32)
        };
        // From `date -u -d ... +%s`
        assert_eq!(date(1_709_210_096), [44, 2, 29, 12, 34, 28]);
        assert_eq!(date(1_798_761_598), [46, 12, 31, 23, 59, 29]);
        assert_eq!(date(1_798_761_600), [47, 1, 1, 0, 0, 0]);
    }
}
