# Where Timbre in Rust stands

## The Linux app

**6 of 7 done.** Finished means: the Rust app does everything today's Linux app does, looks the same, takes at most half its memory, and is released.

A piece is done once it is checked and merged.

1. The window, music, and closing it without stopping the music: done
2. Today's library opens, and a copy of it is kept first: done
3. Import, export and downloads, with files staying in their folders: done
4. Media keys, tray icon, keyboard shortcuts and mouse menus: done
5. Song tags, duplicates, damaged files, repairs and watched folders: done
6. Internet Archive, SoundCloud, tag matches and Discord: done. Only tried with made-up answers, as the cloud can't reach them
7. The AppImage, its updates, and the release: in progress. Left: merging the change that lets GitHub build it, and publishing 2.0.0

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
