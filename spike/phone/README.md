# Risk test on a phone

Throwaway code for step 1 of `docs/progress.md`: does Music Galaxy's playback engine work on an Android phone, and does sound made in Rust go from song to song with the screen off? Nothing here goes into the app as it is. Delete the folder once the risk test is settled.

- `core/`: Rust. Fetches songs with the engine, decodes them (`symphonia`, `libopus`) and plays them (`cpal`) as one unbroken stream. It needs the Music-Galaxy repository beside this one.
- `app/`: the least Java that Android demands: a screen with buttons, a service that keeps the app awake, and the lock screen's buttons.
- `build.sh`: `ANDROID_HOME=... bash spike/phone/build.sh OUT.apk [arm64|x86_64]`. It needs the Android NDK, and Rust's target for that kind of phone.

"Share the results" gives the log. "Gaps" counts silence that nobody asked for.

For trying it without YouTube, put a `songs.txt` in the app's own folder with paths of files instead of YouTube ids.

What it showed about the engine on Android: `rquickjs` needs its `bindgen` option, and the folder with Android's certificates has to be in `SSL_CERT_DIR` before the engine starts. The engine itself needs no change.
