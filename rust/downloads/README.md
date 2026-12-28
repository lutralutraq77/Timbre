# Timbre's downloads

Saves songs from YouTube to play without internet. The app says where the audio comes from by building `Online` on the playback engine.

- `Downloads::download` makes a local song of one from YouTube, two at a time. `existing` finds one that was saved before, `delete` removes its file and `forget` takes it out of the lists.
- `Cache` keeps copies of songs that play or come next. The ones not used for longest make room, but never those given to `protect`.
- Dropping the future of either cancels it.

Tests: `cargo test`, with a stand-in for YouTube. `ffmpeg` must be installed, to make songs that can be read.
