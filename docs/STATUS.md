# Where the Android app in Rust stands

**0 of 10 done.** Finished means: lutralutra's phone runs the Rust app in place of today's, with their own library in it, and it does everything today's app does.

A piece is done once it is checked and merged.

## Pieces

1. The screens (`rust/ui`): in progress. All are there with made-up music; connected to the player, search and downloads in app 0.1; design approved on 28 December 2026. Left: merging
2. Reading today's library (`rust/library`): in progress. Today's app 1.0.2 can save a copy, and app 0.1 opens it. lutralutra's own library opened in 0.3, though not all of it came across, which is fine with them. Left: merging
3. Importing music and audiobooks (`rust/files`): in progress. Connected in app 0.2: files, folders and audiobooks. Left: a try on the phone, and merging
4. Downloads and the offline cache (`rust/downloads`): in progress. Both connected in app 0.2, though the cloud can't fetch the sound itself. Left: a try on the phone, and merging
5. Last.fm (`rust/lastfm`): in progress. Connected in app 0.2, the account encrypted as in today's app. Left: signing in for real, which the cloud can't, and merging
6. Exact sound from files, and export as Original, MP3 320, Opus 128 or a ZIP (`rust/convert`): in progress. Export is connected in app 0.2. HE-AAC and surround AAC play since app 0.3, with Android's own decoder. Left: a try on the phone, and merging
7. YouTube search and songs: in progress. Search, artists, albums and suggestions answer in app 0.1 (`rust/core`). Left: a try on the phone, and merging
8. Player, queue, sleep timer, saved positions and choice of sound output: in progress. Queue, shuffle, repeat, autoplay, sleep timer, saved positions and the lock screen work in app 0.1 in an emulator (`rust/core`, `rust/android`). The choice of sound output is in app 0.2. Left: a try on the phone, and merging
9. The whole app: pieces 1 to 8 connected, and the library saved: in progress. Version 1.0.0 has all of them, and 1.0.0-3 the nine answers in [contradictions.md](contradictions.md), live streams among them. Installing it over today's app works in the emulator with a made-up library. Left: what the phone shows, a live stream above all, and merging
10. Tests on lutralutra's phone and the release: in progress. 1.0.0-4 is with lutralutra. Left: MAPHRA's picture, which isn't quite right yet but good enough for now, their word that the rest is good, and the release

Details of the workflow and the phone tests are in [progress.md](progress.md).
