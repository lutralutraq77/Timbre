# Where the Android app in Rust stands

**0 of 10 done.** Finished means: lutralutra's phone runs the Rust app in place of today's, with their own library in it, and it does everything today's app does.

A piece is done once it is checked and merged.

## Pieces

1. The screens (`rust/ui`): in progress. All are there with made-up music; left: lutralutra's opinion after trying them, and merging
2. Reading today's library (`rust/library`): in progress. Left: a try with a copy of lutralutra's own library, and merging
3. Importing music and audiobooks (`rust/files`): in progress. Written and tested on a computer; left: merging
4. Downloads and the offline cache (`rust/downloads`): in progress. Written and tested without YouTube; left: merging
5. Last.fm (`rust/lastfm`): in progress. Written and tested without Last.fm; left: merging
6. Exact sound from files, and export as Original, MP3 320, Opus 128 or a ZIP (`rust/convert`): in progress. Written and tested on a computer; left: HE-AAC and surround AAC, which today's app plays, and merging
7. YouTube search and songs: in progress. The engine works on the phone; left: search and connecting it to the screens
8. Player, queue, sleep timer, saved positions and choice of sound output: in progress. Playing with the screen off works on the phone; left: the rest
9. The whole app: pieces 1 to 8 connected, and the library saved: not started
10. Tests on lutralutra's phone and the release: not started

Details of the workflow and the phone tests are in [progress.md](progress.md).
