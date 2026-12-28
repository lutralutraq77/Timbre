# The Android app around the Rust parts

- `core/`: lets Java call `rust/core`.
- `app/`: the window with the screens (`Main.java`), and the service that keeps the app alive while it plays and puts the song on the lock screen (`Playback.java`).

Build: `ANDROID_HOME=... SCREENS=folder bash rust/android/build.sh OUT.apk [arm64|x86_64]`. The folder comes from `rust/ui/build.sh`. The app is signed with a throwaway key in `$HOME/.timbre/rusttest.keystore`, so it can't replace the real Timbre. It installs beside it.

A long press on the app's icon has "Open library copy", for the file that today's Timbre saves.

In an emulator: `DEBUGGABLE=1` when building switches on the feature `emulator`, which other builds don't contain. It lets `files/env.txt` in the app's own folder set variables such as `HTTPS_PROXY`, `SSL_CERT_DIR` and `TIMBRE_STAND_IN`.

`REAL=20 NAME=1.0.0` when building makes Timbre itself: its own name, its own package and its own key. It installs over today's app and goes on with its library, of which it first puts a copy into `files/desktop/before-rust`. The number is the version code, which has to rise.
