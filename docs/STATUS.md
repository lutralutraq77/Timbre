# Where the Android app in Rust stands

**0 of 10 done.** Finished means: lutralutra's phone runs the Rust app in place of today's, with their own library in it, and it does everything today's app does.

A piece is done once it is checked and merged.

## Pieces

1. The screens (`rust/ui`): in progress. All are there with made-up music; connected to the player, search and downloads in app 0.1; left: lutralutra's approval of the design, and merging
2. Reading today's library (`rust/library`): in progress. Today's app 1.0.2 can save a copy, and app 0.1 opens it. Left: a try with lutralutra's own library, and merging
3. Importing music and audiobooks (`rust/files`): in progress. Written and tested on a computer; left: merging
4. Downloads and the offline cache (`rust/downloads`): in progress. Downloads work in app 0.1, except that the cloud can't fetch the sound itself. Left: a try on the phone, connecting the offline cache, and merging
5. Last.fm (`rust/lastfm`): in progress. Written and tested without Last.fm; left: merging
6. Exact sound from files, and export as Original, MP3 320, Opus 128 or a ZIP (`rust/convert`): in progress. Written and tested on a computer; left: HE-AAC and surround AAC, which today's app plays, connecting it, and merging
7. YouTube search and songs: in progress. Search, artists, albums and suggestions answer in app 0.1 (`rust/core`). Left: a try on the phone, and merging
8. Player, queue, sleep timer, saved positions and choice of sound output: in progress. Queue, shuffle, repeat, autoplay, sleep timer, saved positions and the lock screen work in app 0.1 in an emulator (`rust/core`, `rust/android`). Left: the choice of sound output, a try on the phone, and merging
9. The whole app: pieces 1 to 8 connected, and the library saved: in progress. App 0.1 has pieces 1, 2, 4, 7 and 8. Left: importing, Last.fm and exporting
10. Tests on lutralutra's phone and the release: not started

Details of the workflow and the phone tests are in [progress.md](progress.md).
