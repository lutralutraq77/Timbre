# Musical

A music-focused Electron desktop port for this Arch Linux laptop, based on the music-player scope of **N-Zik 8.0.0-dev-20260913**. The original ZIP contains Android/Kotlin code; Musical uses a new desktop interface and playback implementation, rather than running the Android application inside a wrapper.

## Open Musical

Find **Musical** in your application menu, or run:

```bash
/home/dan/.local/bin/musical
```

The installed application and source are in `/home/dan/Musical`. Keep this folder in place: the launcher points to it. Closing the window stops playback and saves the library. Reopening restores your queue paused.

## Music features

- Search YouTube for songs and artists, or paste a YouTube song link.
- Live music suggestions after a 200 ms typing pause, automatic song results after 500 ms, recent searches, and matching local songs. Use Up/Down and Enter to choose suggestions, Escape to dismiss, and Ctrl+K to focus search. Repeated queries are cached for five minutes; changing or clearing the query cancels older requests.
- Download an online song with its **↓** button. Choose the filename and folder in the save dialog; progress and cancellation appear above the results. Completed downloads are added to Local music and work offline. Audio is saved in its original format without re-encoding; normally M4A. Up to two downloads can run at once.
- Play audio without a video page.
- Import local files or a music folder, including MP3, M4A, FLAC, Ogg, Opus, WAV, AAC, and WebM. Folder import includes up to 2,000 files per operation, skips symlinks, and does not modify your files.
- Save favourites and playlists containing online and local music.
- Add songs to the queue, select queued songs, and remove upcoming entries.
- Play/pause, previous/next, seek, volume, shuffle, repeat one, and repeat all.
- Enable **Keep it going** to append related songs. For local music, autoplay draws from your imported library. Repeat takes precedence over autoplay.
- Desktop media keys through Chromium's Media Session support. Space toggles playback; Ctrl+Left/Right changes tracks when focus is outside an input or button.

The desktop app omits the Android build system and services, Android updater, social/Discord integrations, promotional and community screens, lyrics tooling, theme catalogues, and the original extensive settings screens. It does not offer account login or migration of the Android database.

## Autoplay changes

The original `PlayerServiceModern.loadFromRadio` only called autofill when `mediaItemCount > 1`, preventing a single-song queue from being extended through that path. `NZikRadio.fetchAndInject` also reset its loading flag only on normal completion, leaving it vulnerable to exceptions. Its queue replacement logic moved the current item before removing entries using the old index.

Musical replaces that flow with a tested player state machine:

- Prefetch recommendations with **zero, one, or two** remaining tracks, including a single-song queue.
- Share one pending recommendation request; if a song ends while it is loading, wait and continue when the result arrives.
- Reset the loading state in `finally`, and allow retries after a request fails.
- Ignore stale results after switching queues and stale stream URLs after selecting another song.
- Deduplicate recommendations against the queue and within the response.
- Respect pause during loading and discard recommendations when autoplay is turned off.
- Give repeat modes priority and avoid playing a shuffled track twice in the same cycle.

If no new recommendations are available, Musical stops and tells you. Retry reloads the current song and retries autoplay. A playback failure is shown explicitly; it does not silently cycle through the entire queue.

## Faster loading

Musical now resolves the next queued song and prebuffers its first 1 MiB while the current song plays. Shuffle reserves its next choice so the song it preloads is the song it plays. Search warms the first result; hovering or keyboard-focusing another song for 250 ms prepares that selection too. Overlapping requests share one extraction. Near the end of long tracks, Musical refreshes aged preloads.

The start buffer is held only in memory, with up to six cached tracks and two background buffer requests at once. Cached bytes play immediately while the rest continues streaming. Audio quality and the original codec selection are unchanged. Retry requests a fresh stream URL. Background preload failures fall back to ordinary loading.

In the live verification on this laptop, a cold online start took 3,585 ms and an automatically prebuffered transition took 18 ms. These are individual measurements, not a guarantee for every song or connection. First-time tracks can still need a few seconds if they were not prepared ahead of time.

## Data and privacy

Library data is stored locally in `~/.config/Musical/library.json`, with atomic writes and a final save when the window closes. Imported tracks reference their original file paths; Musical does not copy or delete them. Removing a track from a playlist or the local library leaves the audio file on disk.

Online search/playback contacts YouTube and Google media servers. No analytics, account credentials, or social integrations are included. The renderer is sandboxed, has no Node access, and receives only a small validated IPC API. Local file access is limited to imported files; audio streams use opaque temporary URLs.

## Dependencies and setup

This installation uses Electron **44.3.0**, a private Python environment with yt-dlp **2026.8.19** and its EJS helper, `/usr/bin/node` for YouTube's JavaScript challenges, and the laptop's FFmpeg/ffprobe for local metadata. Electron and the Python environment are installed inside this directory; no global Python packages were changed.

For a fresh installation on Arch, install `nodejs`, `npm`, `python`, `python-pip`, and `ffmpeg` through your usual package manager, then run:

```bash
./scripts/setup.sh
```

Internet access is required to install dependencies and play online music. YouTube availability, region restrictions, or sign-in requirements can prevent individual tracks from playing. Local music works offline. When YouTube changes its extraction requirements, update the backend:

```bash
.venv/bin/python -m pip install --upgrade 'yt-dlp[default]'
```

The checked-in `requirements.txt` and `package-lock.json` reproduce the versions used for this installation. After upgrading and testing the backend, regenerate requirements with `.venv/bin/python -m pip freeze > requirements.txt` if you want fresh installs to use the update.

## Verification

```bash
npm run check
npm test
```

The unit suite covers queue continuation, delayed recommendations, failed-request recovery, stale result rejection, pause while loading, autoplay off, repeat/shuffle, removal, and input validation. On Node 26, `node --test` may summarize per file; run `node test/player.test.cjs` and `node test/backend.test.cjs` for individual assertions.

The Electron integration harness uses a separate `test-output/profile` and muted audio. Generate its tiny local fixtures and run it from a graphical desktop session:

```bash
mkdir -p test-output
ffmpeg -hide_banner -loglevel error -f lavfi -i 'sine=frequency=220:duration=4' -metadata title='First test track' -metadata artist='Musical test' -y test-output/first.wav
ffmpeg -hide_banner -loglevel error -f lavfi -i 'sine=frequency=330:duration=4' -metadata title='Second test track' -metadata artist='Musical test' -y test-output/second.wav
./node_modules/electron/dist/electron . --smoke-test
# Includes live YouTube playback and automatic related-song continuation:
./node_modules/electron/dist/electron . --smoke-test --online-smoke
```

Integration checks cover actual audio decoding, natural track transitions, pause/resume, playlist/favourite persistence, restored queues, file range requests, and restricted resource access. Screenshots are saved under `test-output/`. Smoke tests use synthetic audio files and do not touch your real library.

## Source and licence

Musical is distributed under GPL-3.0-only; see `LICENSE`, retained from the supplied N-Zik archive. Original project: [N-Zik](https://github.com/N-Zik-Group/N-Zik). The original archive and extracted Android source remain in `/home/dan` for reference.

Runtime dependencies retain their respective licences: [Electron](https://github.com/electron/electron) (MIT plus Chromium notices) and [yt-dlp](https://github.com/yt-dlp/yt-dlp) (Unlicense; see its dependency notices). Runtime implementation follows the official [Electron security guidance](https://www.electronjs.org/docs/latest/tutorial/security), [custom protocol API](https://www.electronjs.org/docs/latest/api/protocol), and [yt-dlp EJS setup documentation](https://github.com/yt-dlp/yt-dlp/wiki/EJS).
