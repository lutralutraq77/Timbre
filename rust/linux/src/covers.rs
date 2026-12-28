//! The pictures inside song files, small enough for the screens

use gtk::gdk_pixbuf::{prelude::*, InterpType, PixbufLoader};
use std::fs;
use std::path::{Path, PathBuf};

/// Now Playing shows them no larger than this
const LARGEST: i32 = 640;

/// A JPEG file with the cover of a song file, made the first time it is asked for. `id` is the song's.
pub fn cover(id: &str, song: &Path, folder: &Path) -> Option<PathBuf> {
    // Every chapter of an audiobook has the same one
    let id = id.split(":chapter:").next()?;
    let name: String = id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' }).collect();
    let kept = folder.join(format!("{name}.jpg"));
    let time = |path: &Path| fs::metadata(path).and_then(|about| about.modified()).ok();
    if time(&kept).is_some_and(|made| time(song).is_some_and(|changed| changed <= made)) {
        return Some(kept);
    }
    let file = fs::File::open(song).ok()?;
    let picture = timbre_files::read(file, &song.file_name()?.to_string_lossy()).ok()?.cover?;
    let small = shrink(&picture.bytes)?;
    fs::create_dir_all(folder).ok()?;
    // Two that make the same one don't get in each other's way
    let new = folder.join(format!("{name}.{:?}.new", std::thread::current().id()));
    fs::write(&new, small).and_then(|()| fs::rename(&new, &kept)).ok()?;
    Some(kept)
}

fn shrink(bytes: &[u8]) -> Option<Vec<u8>> {
    let loader = PixbufLoader::new();
    // A picture can claim to be huge, so it is made small while it is read
    loader.connect_size_prepared(|loader, width, height| {
        let most = width.max(height);
        if most > LARGEST {
            let part = |side: i32| (i64::from(side) * i64::from(LARGEST) / i64::from(most)).max(1) as i32;
            loader.set_size(part(width), part(height));
        }
    });
    let read = loader.write(bytes);
    loader.close().and(read).ok()?;
    let picture = loader.pixbuf()?;
    let (width, height) = (picture.width(), picture.height());
    // JPEG has nothing see-through
    let picture = if picture.has_alpha() { picture.composite_color_simple(width, height, InterpType::Nearest, 255, 8, 0x1e1e1e, 0x1e1e1e)? } else { picture };
    picture.save_to_bufferv("jpeg", &[("quality", "88")]).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gtk::gdk_pixbuf::{Colorspace, Pixbuf};

    /// An MP3 file with nothing but a picture in front of one silent frame
    fn song(folder: &Path, width: i32, height: i32) -> PathBuf {
        let picture = Pixbuf::new(Colorspace::Rgb, true, 8, width, height).unwrap();
        picture.fill(0xff000080);
        let png = picture.save_to_bufferv("png", &[]).unwrap();
        let mut frame = b"\0image/png\0\x03\0".to_vec();
        frame.extend(png);
        let safe = |n: usize| [(n >> 21) as u8 & 127, (n >> 14) as u8 & 127, (n >> 7) as u8 & 127, n as u8 & 127];
        let mut tag = b"APIC".to_vec();
        tag.extend((frame.len() as u32).to_be_bytes());
        tag.extend([0, 0]);
        tag.extend(frame);
        let mut all = b"ID3\x03\0\0".to_vec();
        all.extend(safe(tag.len()));
        all.extend(tag);
        for _ in 0..4 {
            all.extend([0xff, 0xfb, 0x90, 0x00]);
            all.extend([0; 413]);
        }
        let path = folder.join("song.mp3");
        fs::write(&path, all).unwrap();
        path
    }

    #[test]
    fn a_cover_is_made_small_once_and_again_when_the_song_changes() {
        let folder = std::env::temp_dir().join(format!("timbre-covers-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let path = song(&folder, 1600, 800);
        let kept = cover("local:ab:chapter:3", &path, &folder.join("covers")).unwrap();
        assert_eq!(kept, folder.join("covers/local_ab.jpg"));
        let size = |path: &Path| { let p = Pixbuf::from_file(path).unwrap(); (p.width(), p.height()) };
        assert_eq!(size(&kept), (640, 320));
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
        fs::File::options().write(true).open(&kept).unwrap().set_modified(old).unwrap();
        song(&folder, 30, 20);
        assert_eq!(size(&cover("local:ab", &path, &folder.join("covers")).unwrap()), (30, 20));
        assert_eq!(cover("local:none", &folder.join("gone.mp3"), &folder), None);
        fs::remove_dir_all(folder).unwrap();
    }
}
