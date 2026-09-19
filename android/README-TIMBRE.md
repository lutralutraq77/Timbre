# Timbre for Android

Android now launches the actual desktop Timbre interface, generated from the same
`ui/timbre.jsx`, `ui/home.jsx`, CSS and `src/player.js` sources. The previous native
interface is no longer the launcher. Application ID stays
`io.github.lutralutraq77.timbre`; updates retain existing app data and signing.

A local Android bridge implements the desktop API with Media3 playback, Android
file pickers, private file storage, FFmpeg/FFprobe conversion and chapter parsing,
notifications, lock-screen controls, Last.fm and the existing native stream resolver.
No running PC or central server is required. Search uses the desktop search parser
and YouTube Music requests; Android stream URLs come from the existing native engine.

Music, audiobooks/chapter resume, favourites, playlists, queue, themes/custom CSS,
sleep timer, local imports, streaming downloads, offline cache, ZIP exports,
MP3/Opus conversion and audio-output selection use the desktop interface.
Mobile song taps open the popup with Play now, Play next, Enqueue, Add to playlist
and Download. Online library records, favourites and playlists migrate on first
launch; existing on-device records retain MediaStore references. Original native
Room data remains intact. Re-import files if Android no longer grants access.

Platform differences: Android shares files through its chooser, updates through
APK installation, and uses notifications instead of a desktop tray. Discord's
local desktop IPC cannot operate on Android; Settings reports this limitation.
The shared interface does not imply identical personalized recommendations or
automatic PC-library synchronization. Experimental metadata sync remains separate.

## Build

From the repository root, with Node dependencies installed (`npm ci`), Java 21
and an Android SDK installed:

```sh
JAVA_HOME=/path/to/java21 \
ANDROID_HOME=/path/to/android-sdk \
GRADLE_USER_HOME="$HOME/.gradle" \
bash scripts/build-android.sh
```

The SDK needs API 37 and the build tools required by AGP. The script builds the
APK and runs `app.n_zik.android.timbre.*` unit tests. It writes the APK under
`dist/android/` and takes its version from `gradle/libs.versions.toml`.
`TIMBRE_ANDROID_BUILD_DIR` controls intermediate output (default `/tmp/timbre-android-build`).
Gradle's SDK location must agree with `ANDROID_HOME`; remove a stale ignored
`android/local.properties` or update its `sdk.dir` value.

## 1.2.0 desktop-interface port

The build script generates Android assets directly from the desktop sources before
Gradle runs. A clean checkout must use `scripts/build-android.sh` so these assets
exist. Desktop and Android API bridges differ; the application interface and queue
state machine are shared. The original native source is retained for its playback,
download and database services and to preserve existing data.

This is a debug-signed preview. Build and regression checks pass; complete native
runtime validation is still pending because the available emulator repeatedly
crashed in host KVM. See `../VALIDATION.md` for exact evidence and limits.

## 1.1.4 main preview

- Removed inline song-row play and download buttons; actions live in the popup.
- Download is available in both song and video popups, with cancel/remove states.
- Desktop right-click menus also include Download for streamed songs.
- Main-branch build, without experimental sync. Full Android parity remains pending.

## 1.1.3 preview

- Song-row taps open actions; a separate play button retains immediate playback.
- Play next, Enqueue and Add to playlist appear together at the top of song popups.
- Playlist shortcuts retain the existing playlist picker and creation workflow.
- Selection mode keeps its existing tap handler.
- This is a menu update, not the completed desktop-equivalent Android port.
- Build and unit tests verified; physical-device runtime testing remains outstanding.

## 1.1.2 preview

- Three bounded audio download workers, with idle threads released after 30 seconds.
- Download preparation and progress reporting use a separate coroutine dispatcher,
  so active transfers cannot occupy their executor threads.
- Existing three-download concurrency, retry, cancellation, and queue behavior retained.
- Debug-signed preview using the same local signing identity as earlier previews.
- Build and unit tests verified; physical-device runtime testing remains outstanding.

See `PROVENANCE.md` and `LICENSE` for upstream attribution and licensing.
