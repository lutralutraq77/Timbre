# Timbre

A music and audiobook player for Android and Linux. It plays your own files and songs from YouTube Music, without ads, an account or a server.

## Get it

**Android 8 or newer, 64-bit (arm64):** download the APK from [Releases](https://github.com/lutralutraq77/Timbre/releases) and open it on your phone. To update, install the new APK over the old one. Your library stays.

Only the old test versions 1.1.x to 1.2.9 can't be updated this way: Android asks you to uninstall them first, which deletes their library, playlists and downloads.

**Linux (x86_64):** install FFmpeg with your package manager, download the AppImage from [Releases](https://github.com/lutralutraq77/Timbre/releases), allow it to run and open it:

```sh
chmod +x Timbre-*.AppImage
./Timbre-*.AppImage
```

It updates itself: a new version downloads in the background and installs when you choose Quit Timbre. If it says that FUSE is missing, start it with `--appimage-extract-and-run` after its name. You can also [build it yourself](#linux).

## What it does

- Searches and streams YouTube Music, including live streams
- Plays local music and audiobooks, with chapters and saved positions
- Downloads songs to play without internet
- Queue, playlists, favourites, shuffle, repeat, sleep timer, and autoplay that continues with similar songs
- Exports your library as original files, MP3 320 or Opus 128
- Last.fm scrobbling, dark and light themes, and your own CSS

The Linux app also edits song tags, finds duplicates and damaged files, watches music folders, searches the Internet Archive and SoundCloud, and shows what you play on Discord.

Your library stays on your device, and Timbre has no analytics. Online features contact YouTube and Google. Last.fm and Discord are only contacted if you connect them.

## Build it

### Linux

You need Node.js 22 or newer, npm, Python 3 with pip, and FFmpeg.

```sh
./scripts/setup.sh          # installs everything, tests it and adds Timbre to the application menu
npm start                   # runs it from the source
```

To make an AppImage, which ends up in `dist/`:

```sh
npm run prepare-release && npm run dist
npm run install-appimage    # optional: installs it for your user
```

If songs stop playing, get the newest code and run `./scripts/setup-engine.sh` to rebuild the playback engine.

The library is kept in `~/.config/Musical`, after the app's old name.

### Android

You need Rust, the Android SDK with its NDK, Java, `wasm-bindgen` (see [rust/ui](rust/ui/README.md) for its version), and [Music Galaxy](https://github.com/lutralutraq77/Music-Galaxy) cloned beside this folder, because Timbre uses its playback engine.

```sh
npm ci && npm run build-ui
CSS=src bash rust/ui/build.sh /tmp/screens
ANDROID_HOME=/path/to/sdk SCREENS=/tmp/screens bash rust/android/build.sh Timbre.apk
```

This makes a test app that installs beside the real one. [rust/android](rust/android/README.md) explains release builds and signing.

## Where things are

| Folder | What it holds |
| --- | --- |
| `rust/` | The Android app: core, screens and the Android part around them |
| `src/`, `ui/` | The Linux app (Electron) and its interface. The Android app uses its style sheet and icons |
| `rust/linux/` | The Linux app in Rust, which will take the place of the one above. Not released yet |
| `engine/`, `vendor/` | The Linux app's playback engine, and the code from others that it is built on |
| `scripts/`, `test/` | Setup, builds and tests |
| `docs/` | Plans, decisions and lessons |
| `themes/` | A theme to paste into Preferences → Custom CSS |

Run the tests with `bash scripts/check.sh` for the Linux app, and `cargo test` in a folder of `rust/` for that part of the apps in Rust.

## Licence and credits

[GPL-3.0](LICENSE). Timbre began as a port of [N-Zik](https://github.com/N-Zik-Group/N-Zik), and its Linux app plays YouTube with [InnerTubeX](https://github.com/MetrolistGroup/innertubex). Timbre is not connected to YouTube or Google.
