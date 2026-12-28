# Timbre's audio files

Turns audio files into songs and audiobook chapters, as today's Android app does with FFmpeg: tags, cover, length and chapters. Knows nothing of Android, so it takes paths or open files.

- `import` copies one file into the app's folder and gives its songs and their entries for `files.json`
- `read` and `songs` do the same without copying
- `audio_files` searches a folder, `usage` counts the space that music takes
- `Source` opens a file for symphonia, also WebM files with chapters, which symphonia 0.6.1 refuses

Differences from today's app: tags of Ogg and Opus files are found too, and a cover is kept as it is in the file instead of being made into a JPEG again.

Tests: `cargo test`. They make files with `ffmpeg` and compare the answers with those of `ffprobe`, so both must be installed.
