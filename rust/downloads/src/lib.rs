//! Saves songs from YouTube to play without internet: downloads, which stay until the user deletes
//! them, and the offline cache, which makes room by itself.
//!
//! Dropping the future of a download cancels it, and nothing is left behind. Files that are left
//! when the app is killed halfway end in `.part`: `Cache::open` and `Downloads::open` remove them.

mod cache;
mod download;
mod fetch;

pub use cache::{Cache, Status, LEAST_MB, MOST_MB, USUAL_MB};
pub use download::{delete, existing, forget, Downloaded, Downloads};
pub use fetch::{Broken, Online, Remote};
