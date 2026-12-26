# Timbre

A music-focused Electron desktop port for this Arch Linux laptop, based on the music-player scope of **N-Zik 8.0.0-dev-20260913**. Timbre uses the supplied Timbre interface and runs the same **InnerTubeX v0.6.0 Kotlin extraction engine** used by the supplied N-Zik source. Android host services are adapted to Electron and a private JVM; the original common/desktop library source is compiled unchanged.

## Open Timbre

Find **Timbre** in your application menu, or run:

```bash
/home/dan/.local/bin/timbre
```

The installed application and source are in `/home/dan/Musical`. Keep this folder in place: the launcher points to it. Closing the window keeps playback running in the background. Reopen Timbre to return to the same player; use Quit to exit.

## Music features

- Search YouTube Music for songs, covers and music videos, or paste a YouTube song link. Combined search keeps the best-match card and its artist/channel name.
- Live music suggestions after a 120 ms typing pause, automatic song results after 250 ms, recent searches, and matching local songs. Use Up/Down and Enter to choose suggestions, Escape to dismiss, and Ctrl+K to focus search. Repeated queries are cached for five minutes; changing or clearing the query cancels older requests.
- Download an online song with its **↓** button. Choose the filename and folder in the save dialog; progress and cancellation appear above the results. Completed downloads are added to Local music and work offline. Audio is saved in its original format without re-encoding; normally M4A. Up to two downloads can run at once.
- Play audio without a video page.
- Import local files or a music folder, including MP3, M4A, FLAC, Ogg, Opus, WAV, AAC, and WebM. Folder import includes up to 2,000 files per operation, skips symlinks, and does not modify your files.
- Save favourites and playlists containing online and local music.
- Add songs to the queue, select queued songs, and remove upcoming entries.
- Play/pause, previous/next, seek, volume, shuffle, repeat one, and repeat all.
- Enable **Autoplay** to append related songs. For local music, autoplay draws from your imported library. Repeat takes precedence over autoplay.
- Desktop media keys through Chromium's Media Session support. Space toggles playback; Ctrl+Left/Right changes tracks when focus is outside an input or button.

The desktop app omits the Android build system and services, Android updater, promotional and community screens, lyrics tooling, theme catalogues, and the original extensive settings screens. It does not offer account login or migration of the Android database.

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

YouTube playback is resolved by the original InnerTubeX engine, including its client selection, cipher management, remote player configuration, media probing and fallback strategy. N-Zik's original token-generation HTML runs in a hidden sandboxed Electron window with networking disabled; the host performs its bounded attestation requests. The former yt-dlp stream extractor is no longer used for playback or downloads.

Stream failures trigger up to three recovery attempts, with a one-second delay, fresh extraction and restoration of the song position. If another song can follow, a song that autoplay reached or that stalled halfway gets less time: after 40 seconds without sound, or 10 seconds when the next song is ready, autoplay moves on instead of trying again. Failed client profiles are avoided for five minutes; a changed cipher configuration clears those failures. Pausing, stopping or choosing another song cancels recovery. The engine's bounded-range requirements are honored during streaming, seeking and downloads.

If no new recommendations are available, Musical stops and tells you. Retry reloads the current song and retries autoplay. A playback failure is shown explicitly; it does not silently cycle through the entire queue.

## Faster loading

Musical starts the JVM and invokes InnerTubeX's own preparation routine while the window opens. This prepares player configuration, cipher code and token support in the background. Playback requests do not wait for the entire preparation job; offline or failed preparation does not prevent the app from opening. A restored queue stays paused while its selected song is resolved and buffered for Play.

The measured first-song extraction fell from 2,207 ms to 317 ms after preparation, which itself took 7,480 ms in the background. The live UI test started online audio in 542 ms, transitioned to the next buffered song in 11 ms, and started a prepared restored selection in 76 ms. These are individual observations; immediate clicks before preparation finishes and network conditions can produce different timings.

Musical now resolves the next queued song and prebuffers its first 1 MiB while the current song plays. Shuffle reserves its next choice so the song it preloads is the song it plays. Search warms the first result; hovering or keyboard-focusing another song for 250 ms prepares that selection too. Overlapping requests share one extraction. Near the end of long tracks, Musical refreshes aged preloads.

The start buffer is held only in memory, with up to six cached tracks and two background buffer requests at once. Cached bytes play immediately while the rest continues streaming. The original engine selects the audio format and quality. Retry requests a fresh stream URL. Background preload failures are tried again while the current song plays, and otherwise fall back to ordinary loading.

In the first live InnerTubeX verification on this laptop, a cold online start took 3,947 ms and an automatically prebuffered transition took 21 ms. These are individual measurements, not a guarantee for every song or connection. First-time tracks can still need a few seconds if they were not prepared ahead of time.

## Data and privacy

Library data is stored locally in `~/.config/Musical/library.json`, with atomic writes and a final save when the window closes. Imported tracks reference their original file paths; Musical does not copy or delete them. Removing a track from a playlist or the local library leaves the audio file on disk.

Online search/playback contacts YouTube and Google media servers. No analytics or YouTube account credentials are used. Optional Last.fm, Discord and GitHub update connections are described below. The JVM bridge uses private process pipes. Playback tokens stay in memory; their hidden Electron window has no Node access and cannot make network requests. The renderer is sandboxed, has no Node access, and receives only a small validated IPC API. Local file access is limited to imported files; audio streams use opaque temporary URLs.

## Dependencies and setup

This installation uses Electron **44.3.0**, InnerTubeX **v0.6.0**, a private Temurin **21.0.12.1+1** Java runtime, Kotlin **2.4.10**, Ktor **3.5.2**, and Gradle **9.7.1**. The private Python environment still provides yt-dlp **2026.8.19** for link metadata and related-song discovery, not stream extraction. FFmpeg/ffprobe handles local metadata. All app-specific runtimes remain inside this directory; system Java and Python packages are not changed.

`engine/` builds the small host bridge plus the unchanged source under `vendor/innertubex-0.6.0`. `vendor/n-zik-playback/` retains the original GPL-3.0 token HTML and provenance. `scripts/setup-engine.sh` downloads a pinned, checksum-verified Linux x86_64 JDK and builds the desktop engine.

For a fresh installation on Arch, install `nodejs`, `npm`, `python`, `python-pip`, and `ffmpeg` through your usual package manager, then run:

```bash
./scripts/setup.sh
```

Internet access is required to install dependencies and play online music. YouTube availability, region restrictions, or sign-in requirements can still prevent individual tracks from playing. Local music works offline. To rebuild the pinned playback engine:

```bash
./scripts/setup-engine.sh
```

The engine refreshes N-Zik's remote player configuration when a stream is rejected. Library upgrades require updating the pinned InnerTubeX source and validating the desktop bridge. Updating yt-dlp affects metadata requests only. Python and Electron versions are recorded in `requirements.txt` and `package-lock.json`.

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
# Original engine across multiple songs, and the N-Zik token port:
./node_modules/electron/dist/electron test/engine-smoke.cjs
./node_modules/electron/dist/electron test/token-port-smoke.cjs
# Complete search/download/playback and recovery run:
./node_modules/electron/dist/electron . --smoke-test --online-smoke --search-download-smoke --recovery-smoke
```

Integration checks cover actual audio decoding, natural track transitions, pause/resume, playlist/favourite persistence, restored queues, file range requests, and restricted resource access. Screenshots are saved under `test-output/`. Smoke tests use synthetic audio files and do not touch your real library.

## Source and licence

Musical is distributed under GPL-3.0-only; see `LICENSE`, retained from the supplied N-Zik archive. Original project: [N-Zik](https://github.com/N-Zik-Group/N-Zik). The original archive and extracted Android source remain in `/home/dan` for reference.

Runtime dependencies retain their respective licences: [Electron](https://github.com/electron/electron) (MIT plus Chromium notices) and [yt-dlp](https://github.com/yt-dlp/yt-dlp) (Unlicense; see its dependency notices). Runtime implementation follows the official [Electron security guidance](https://www.electronjs.org/docs/latest/tutorial/security), [custom protocol API](https://www.electronjs.org/docs/latest/api/protocol), and [yt-dlp EJS setup documentation](https://github.com/yt-dlp/yt-dlp/wiki/EJS).

The original [InnerTubeX v0.6.0](https://github.com/MetrolistGroup/innertubex/tree/v0.6.0) source and licence are included in `vendor/`. The private Temurin runtime includes its own licence notices. Android audio decoding is replaced by Electron's audio element; the shared stream-extraction core runs as Kotlin/JVM code.

## Automatic updates (Linux AppImage)

The packaged AppImage includes Electron, the Java runtime, the compiled playback
engine and standalone yt-dlp metadata helper. It checks GitHub Releases 15 seconds
after launch and every six hours while open. Stable newer versions download in the
background, pass electron-updater's SHA-512 check, and install when you choose **Quit Timbre**. It
never restarts playback to install. Offline/update failures leave playback usable.
There is no separate service running after Musical quits. Library data stays in
`~/.config/Musical`, outside the application and update cache.

Build and install on this Linux x86_64 laptop:

```bash
npm ci
npm run prepare-release
npm run dist
npm run install-appimage
```

The application-menu entry and `musical` command use
`~/.local/opt/musical/Musical.AppImage`. `npm start` still runs the development
source, where automatic installation is disabled. The AppImage requires working
FUSE support (or the AppImage runtime's extract-and-run mode). System Node and
ffprobe remain optional helpers for metadata; the playback engine is bundled.

**Private feed access:** `update-feed.json` currently points to the private
`lutralutraq77/Timbre` repository. The installed app cannot fetch private releases
until this laptop is connected. Run `node scripts/connect-updates.cjs` in a terminal
and enter a fine-grained GitHub token restricted to this repository with
**Contents: Read-only** permission. Input is hidden; the token is verified and
stored only at `~/.config/Musical/github-update-token` with owner-only permissions.
It is never included in builds, renderer messages or logs. Reopen Musical after
connecting. A `GH_TOKEN` supplied to the process also works. Token expiry or revoked
access is reported in the update status. Do not paste credentials into chat or
commit them. Public release hosting is possible by changing the feed at build time;
this does not require making the development repository public.

**Releasing fixes:** automatic updates deliver releases; they do not independently
rewrite Musical or upgrade untested engine dependencies. Bump `package.json` and
its lockfile together, test, and push a matching `vX.Y.Z` tag after uploading the
source changes. `.github/workflows/release.yml` builds and publishes the AppImage,
`latest-linux.yml` and corresponding source archive to the private repository.
Alternatively use `npm run prepare-release && npm run release` with a publishing
`GH_TOKEN` set locally. Never embed a publishing token in the app. Both the asset
and manifest must exist in a published release for clients to receive it. The
workflow is uploaded; release publication and client access still need to be completed.

Implementation follows the official
[electron-updater guide](https://www.electron.build/docs/features/auto-update/).
The installation lifecycle and download integrity can be tested against a local,
isolated feed with `electron test/update-download-smoke.cjs` after building.

## Timbre interface (1.2.0)

The application is now named **Timbre**. Its interface is compiled from the supplied
`Timbre 2.dc.html`, retained unchanged as `ui/reference.html`. The compiler turns
that template into bundled React code; no online design framework, icon CDN or
runtime evaluation is required. `ui/timbre.jsx` connects its controls to the real
player. Run `npm run build-ui` after editing UI sources.

**GNOME HIG layout (1.3.0+).** The window layout now follows the GNOME Human
Interface Guidelines while keeping Timbre's Dark and Paper colours. The markup is
`ui/shell.html` and the styles are `ui/hig.css`; `ui/reference.html` is kept as the
original design and still supplies the component logic. `<x-slot call="name">`
in the shell inserts a render method from `ui/timbre.jsx`. Desktop uses a split
view: a sidebar with its own header bar and the main menu (☰, also F10), and a
content header bar with a back button and the search entry. Imports, export,
Preferences (Ctrl+,), keyboard shortcuts and Quit (Ctrl+Q) live in the main menu.
Lists are boxed lists, on/off settings are switches, choices are toggle groups
instead of drop-downs, and empty views are status pages. Phone-width layouts keep
the geometry checked by `test/timbre-smoke.cjs`. The dark and Paper themes,
sidebar/top navigation, narrow layout, album/artist/track views, settings panels,
player and overlays retain the reference's styling and geometry. Library contents
come from your own files and saved online tracks, rather than its demonstration
catalogue. Added Musical controls live in the same menus and settings.

- Search retains live suggestions, history, immediate repeated suggestions,
  keyboard selection, online songs and direct YouTube links. Online results can
  be played, queued, favourited, put in playlists, downloaded or saved to the library.
- Import files/folders using the gear menu. Choose **Import audiobooks** for
  ordinary audio files that should be treated as books; M4B and audiobook-tagged
  files are recognized automatically. Chapters come from ffprobe, resume positions
  persist, and chapter playback respects the file's start/end offsets.
- The sleep timer pauses real playback after the selected listening time or at
  the end of a song/chapter. Queue, shuffle, repeat, retry/recovery, automatic
  recommendations, preload, media keys and paused restore remain supported.
- Export local albums/books to ZIP in Original, MP3 320 or Opus 128 format.
  Originals are copied without conversion; a chaptered original is included once.
  Conversions use the system FFmpeg. Jobs show progress and can be cancelled.
  Online tracks must be downloaded before library export. Track menus also save
  individual originals or converted audio without deleting the source.
- Output selection lists actual system devices using Electron's audio output API.
  The offline cache stores completed online audio in the existing profile, with
  an adjustable 128–4096 MB limit and eviction of least recently used files.
  A track is available offline only after its background download finishes.
- Custom CSS, theme and navigation preferences persist. Track information and
  most-played shelves use real metadata/listening counts.
- Last.fm uses an API key/shared secret and browser approval; enter credentials
  using **Settings → Last.fm → Connect**. Tracks longer than 30 seconds are
  scrobbled after half their duration or four minutes of actual listening.
  Audiobooks are excluded. Connection credentials are stored only in the local
  profile in an owner-only file, separate from exported music.
- Discord rich presence uses the local desktop client's IPC socket. Supply your
  Discord application ID in Settings. It retries connection five times, deduplicates
  updates, handles seeks, and can hide all audiobook title/timing information.
  Both integrations are opt-in; an unconfigured account is never shown as connected.

The profile deliberately stays at `~/.config/Musical` so existing playlists,
favourites, queue, imported file permissions and update credentials are preserved.
The application menu and new `timbre` command use the renamed package; the old
`musical` command remains an alias. AppImage storage and GitHub update repository
retain their stable internal names for upgrade compatibility. GitHub update
hosting/access is still pending the earlier connection setup; renaming does not
activate that feed.

Additional checks: `test/timbre-smoke.cjs` runs through the main app with
`--smoke-test` / `--online-smoke`; it uses an isolated profile and real local,
chapter, conversion, export, search and playback tests. No test modifies the
user's library. Last.fm/Discord credentialed end-to-end tests require the user's
accounts and a running Discord client; unit tests cover signing and privacy.

## Music discovery and compact player

Music opens on a populated discovery page with quick picks, recommendations,
mood filters and shelves from your listening history and saved music. Artists
has a dedicated navigation entry. The expanded player renders the current song
artwork and a scrollable queue beneath the progress/playback controls. Queue rows
show the current song and let you play or remove tracks. In narrow windows the heart and playback buttons share a row, with
a centered, full-width seek bar below them.

## Song tags

Right-click a song saved on this computer, or open its **⋯** menu, and choose
**Edit tags…**. **Find Matches** looks the song up on Deezer, and on MusicBrainz
when Deezer finds little, and lists the results with the closest length and name
first. Picking one fills in the form; nothing is written until **Save to File**.
You can also type the tags yourself without looking anything up.

- MP3, FLAC, M4A, M4B, OGG, Opus, WAV and WebM files can be tagged. Raw `.aac`
  files cannot store proper tags. WebM needs the system FFmpeg.
- The tags go into a copy, which then replaces the original in one step. The audio
  is not re-encoded, and covers and other tags are kept.
- Downloads and **Save as** files made from online songs are tagged with the title,
  artist and album Timbre already knows. If that fails the song is still saved.
- **Find Matches** sends the song's title and artist, or the text you
  typed, to those services. Nothing is looked up automatically.
- Covers are not added to files, and audiobooks are not included.

`src/tag-matching.cjs` ranks the matches and is ported from Audical. Tags are written
with `node-taglib-sharp` (LGPL-2.1-or-later).

## Looking after the library

These desktop features are ported from Audical, or rebuilt after it, and need no server.

- **Music folders** (Preferences): folders you add are checked when Timbre starts and with
  **Check Now**. New files are added and edited tags are read again. Moved or renamed files
  keep their place in playlists. Songs whose files are gone are only listed; you decide
  whether to remove them. A folder on a drive that is not connected is left alone.
  Folders imported before this version need to be added once more. The library holds up
  to 10,000 tracks.
- **Find Duplicates** compares the sound of the first minute of each song, so it finds copies
  in other formats and with other tags. **Remove** keeps the file on disk, **Trash** moves it
  to the system trash. Playlists and favourites switch to the copy that stays.
- **Check Files** decodes every file. FLAC is compared with its built-in checksum; other
  formats are checked for missing sound. It also notices files whose contents changed
  although their date did not. Nothing is repaired or deleted.
- **Repair audio…** in a song's menu saves a cleaned FLAC or MP3 copy beside the original.
  It removes clicks, hiss and vinyl noise. The option for dull files adds imitated treble
  and cannot recover what compression removed.
- **Playlists** can be reordered by dragging, or with **Move up** and **Move down**.
- **Last.fm** plays that could not be sent are kept in `scrobbles.json` and sent later, for
  up to two weeks.
- **Statistics** show sizes, formats and what you play most.

Search can also look on the **Internet Archive** and **SoundCloud**. Results are saved to a
folder you choose rather than streamed. SoundCloud songs are only saved when the artist
offers them for download. Soulseek is not included, because it needs a separate server.

## Background playback

Closing the window keeps Timbre and its playback queue running. Use the tray icon
or launch Timbre again to reopen the same player. The tray includes Play/Pause,
Next and Previous. To stop the app completely, choose **Quit Timbre** in the tray
or Settings, or press Ctrl+Q. No automatic startup at login is enabled.

The optional `themes/mainlib.css` matches Mainlib’s ember terminal palette. Paste
it into Settings → Custom CSS and press Apply.

## Stream downloads, queue controls, and Android

Download the current online song using the download icon in the bottom player or
**Download song** in expanded Now Playing. Playback continues during the save.
Completed offline-cache audio is reused when available; otherwise the original
stream is downloaded. Files keep their original M4A/WebM format and are added to
the local library. Progress and cancellation remain available in the library view.

Use the **+** buttons on Quick picks, discovery cards, online results, and playable
search suggestions to append songs to the queue. Library track menus also provide
**Add to queue**. Adding a song preserves the current song and playback position.

The native Android port, build instructions, supported features, and desktop-only
limitations are documented in [android/README-TIMBRE.md](android/README-TIMBRE.md).

## 1.2.5 desktop refresh

The desktop AppImage includes the current shared UI, faster library grouping,
render caches, artwork/metadata fixes and player controls. Desktop Keyboard and
Navigation settings, search overlay, Discord, Last.fm, local/online playback,
downloads, playlists, audiobooks, export/conversion and background playback remain.
The private update feed now uses the repository's current Timbre name. Android's
new inline search screen is platform-specific; desktop keeps its existing search.
