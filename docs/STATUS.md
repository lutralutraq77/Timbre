# Where Timbre in Rust stands

## The Linux app

**0 of 7 done: all are built, none is merged yet.** Finished means: the Rust app does everything today's Linux app does, looks the same, takes at most half its memory, and is released.

A piece is done once it is checked and merged. Each of these was tried in the real window, unless it says otherwise.

1. The window, music, and closing it without stopping the music: in progress. Left: lutralutra's try, and merging
2. Today's library opens, and a copy of it is kept first: in progress. Left: lutralutra's own library, and merging
3. Import, export and downloads, with files staying in their folders: in progress. Left: a download from YouTube, whose sound the cloud can't fetch, and merging
4. Media keys, tray icon, keyboard shortcuts and mouse menus: in progress. Left: a try on a real desktop, and merging
5. Song tags, duplicates, damaged files, repairs and watched folders: in progress. Left: merging
6. Internet Archive, SoundCloud, tag matches and Discord: in progress. Only tried with made-up answers, as the cloud can't reach them. Left: a real try, and merging
7. The AppImage, its updates, and the release: in progress. 8 MB instead of 395 MB. Left: merging, building it on GitHub (`release.yml` still builds the Electron app; changing it needs lutralutra's yes), and the release

## The Android app

**10 of 10 done.** All are merged, and version 1.0.0 is released. Finished means: lutralutra's phone runs the Rust app in place of today's, with their own library in it, and it does everything today's app does.

### Pieces

1. The screens (`rust/ui`): done
2. Reading today's library (`rust/library`): done
3. Importing music and audiobooks (`rust/files`): done
4. Downloads and the offline cache (`rust/downloads`): done
5. Last.fm (`rust/lastfm`): done. Signing in for real couldn't be tried in the cloud
6. Exact sound from files, and export (`rust/convert`): done
7. YouTube search and songs: done
8. Player, queue, sleep timer, saved positions and choice of sound output: done
9. The whole app: done
10. Tests on lutralutra's phone and the release: done. Known fault: MAPHRA's picture isn't quite right, "good enough for now"

Details of the workflow and the phone tests are in [progress.md](progress.md).
