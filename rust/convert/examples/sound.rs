//! Writes the sound of a file as raw numbers, to compare it with FFmpeg's:
//! `sound FILE OUT [from second]`. Also for trying Android's own decoder in an emulator.

use std::io::Write;

fn main() -> Result<(), String> {
    let mut words = std::env::args().skip(1);
    let (Some(file), Some(out)) = (words.next(), words.next()) else { return Err("usage: sound FILE OUT [from second]".into()) };
    let mut sound = timbre_convert::Sound::open(std::fs::File::open(&file).map_err(|e| e.to_string())?, &file)?;
    if let Some(from) = words.next() {
        sound.jump(from.parse().map_err(|_| "from which second?")?)?;
    }
    println!("{} Hz, {} channels in the file", sound.rate(), sound.channels());
    let mut out = std::io::BufWriter::new(std::fs::File::create(out).map_err(|e| e.to_string())?);
    while let Some(frames) = sound.read()? {
        for side in frames.iter().flatten() {
            out.write_all(&side.to_le_bytes()).map_err(|e| e.to_string())?;
        }
    }
    out.flush().map_err(|e| e.to_string())
}
