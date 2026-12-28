# The Linux app

The window, and all that only a Linux computer has, around `rust/core` (the player) and `rust/ui` (the screens). It needs WebKitGTK 4.1, and FFmpeg for damaged files, repairs, duplicates and the tags of WebM files.

| File | What it does |
| --- | --- |
| `main.rs`, `pages.rs`, `place.rs` | The window, the screens in it, and where things are kept |
| `bridge.rs` | What the screens can ask for |
| `movein.rs` | Brings the library of the Electron app along |
| `folders.rs`, `duplicates.rs`, `care.rs`, `tags.rs`, `ffmpeg.rs` | The user's own files |
| `sources.rs`, `lookup.rs`, `matching.rs` | Internet Archive, SoundCloud, and tags from Deezer and MusicBrainz |
| `desktop.rs`, `tray.rs`, `discord.rs` | Media keys, the icon in the tray, and Discord |
| `updates.rs` | Replaces the AppImage when the user quits |

## Build

On Arch: `sudo pacman -S webkit2gtk-4.1 ffmpeg squashfs-tools`, Rust, and `wasm-bindgen` as `rust/ui/README.md` says. Music-Galaxy has to lie beside Timbre.

```sh
COMPUTER=1 bash rust/ui/build.sh /tmp/screens
SCREENS=/tmp/screens bash rust/linux/build.sh /tmp/out
```

With `TRIAL=1` before the second line it becomes "Timbre (trial)", which has its own library and doesn't update itself. Without it, `/tmp/out` also gets `latest-linux.yml`.

## Release

Raise `version` in `Cargo.toml`, merge, then publish a release on GitHub with the tag `v` and that version, marked as latest: installed copies look there. `.github/workflows/release.yml` builds the files and puts them into it, in about ten minutes. It takes the playback engine from the commit in `ENGINE`: change that with the engine you tested.

## Test

`cargo test --release`, with FFmpeg installed.
