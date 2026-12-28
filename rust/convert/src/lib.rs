//! Turns audio files into sound, and sound into MP3 and Opus files. Knows nothing of Android: it
//! takes paths or open files.

mod export;
mod mp3;
mod opus;
mod resample;
mod sound;
mod surround;
#[cfg(target_os = "android")]
mod system;
pub mod zip;

pub use export::{convert, file_name, safe, Format, Library, CANCELLED};
pub use sound::{Frame, Sound};
