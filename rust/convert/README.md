# Timbre's sound: playing and exporting

Turns audio files into sound, and sound into MP3 and Opus files, which today's Android app leaves to FFmpeg. Knows nothing of Android, so it takes paths or open files.

- `Sound` opens a file and gives it as left and right, from any second on. It also takes a source that is still arriving. `stop_at` ends it at a chapter's end.
- `convert` makes one MP3 (320 kbit/s, LAME) or Opus file (128 kbit/s, libopus) of a song or chapter, with its title, artist, album, year and number
- `file_name` says what to call an exported song
- `Library` writes many songs into a ZIP file, one `add` for each song, and works above 4 GB. It writes straight to where it is told, without going back. After an error or "Export cancelled", what is there is no ZIP file: remove it.

What was fixed around symphonia 0.6.1: M4A files start and end where the song does, a jump lands on the exact frame (Opus in WebM too, where symphonia can land seconds late), and M4A files can be played again after their end. A WebM file can end up to 20 ms late, with silence.

**Missing: HE-AAC and AAC with more than two channels.** Symphonia decodes neither, so such songs and audiobooks can be imported but not played or converted yet, and the error says so. Surround Opus is decoded here with libopus.

Differences from today's app: exported files get the tags that Timbre shows, where FFmpeg copied those in the file. Sound with more than two channels becomes stereo. MP3 files are always at 32, 44.1 or 48 kHz, because lower ones can't have 320 kbit/s.

Tests: `cargo test`. They compare with `ffmpeg` and `ffprobe`, and check ZIP files with `python3` and `unzip`, so these must be installed. `cargo test --release -- --ignored` also makes a ZIP of more than 4 GB and needs 5 GB of space.
