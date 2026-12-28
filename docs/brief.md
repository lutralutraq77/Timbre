# Brief: Timbre in Rust

Draft of 28 December 2026, waiting for the user's yes.

**For:** one person, the user, on their Linux computer, to play their own music and audiobooks and songs from YouTube Music.

**Why:** the same Timbre, without Electron, Java and Python inside it, so it is lighter and starts sooner.

**Built in:** Rust, with the playback engine from Music Galaxy. Timbre's present screens are kept and shown in a Rust window, so the screens themselves stay JavaScript. Today's Timbre is the reference for how everything looks and works.

## Must have

1. It opens your present library: songs, playlists, favourites, queue, settings and audiobook positions. The old files stay untouched, so you can go back.
2. Local music and audiobooks play, with chapters, saved positions and the sleep timer.
3. Songs and live streams from YouTube Music can be searched and played, and a song that breaks off recovers by itself.
4. Queue, shuffle, repeat and autoplay work as now, and the next song starts without a wait.
5. Songs can be downloaded, and play without internet.
6. The screens look and work as they do now, themes and your own CSS included.
7. Media keys, the tray icon, playing with the window closed and choosing the sound output work.
8. Looking after the library works: music folders, tags, duplicates, file checks, repair, export and statistics.
9. Last.fm, Discord, the Internet Archive and SoundCloud work as now.
10. It comes as an AppImage that updates itself.
11. It uses at most half the memory of today's Timbre, measured on your computer while playing the same song.

## Not in the first release

- The Android app. It stays as it is, and moving it to Rust gets a brief of its own.
- New features, a new design, and sync between devices.

## Time budget

No date. Stop after the third feature and decide whether to go on: by then local and online songs play in the new app, and it can be compared with the old one.

## Stop or rethink if

- The present screens don't work properly in a Rust window, or memory doesn't drop by half.
- Your library can't be carried over without loss.
- The new app plays fewer songs than today's Timbre on your computer.
