# Timbre for Android

Native Android port based on the supplied GPL-3.0 N-Zik source. Application ID:
`io.github.lutralutraq77.timbre`. Android 7.0 (API 24) or newer is required.

Includes online search/discovery, streaming, local music, favourites, playlists,
queue management, background playback, lyrics, download progress/cancellation,
and offline playback. Tap a song row to open **Play next**, **Enqueue**, and **Add to playlist**.
Select **Play now** inside the popup for immediate playback. Long-press menus remain available.
Enqueue adds to the end without replacing playback. The expanded player's download button saves streamed songs
for offline playback. Existing downloads and library data survive in-place updates.

The native interface follows Timbre's colours and music-first navigation. Desktop
custom CSS, audiobook chapter tools, and ZIP/format-conversion exports are not
part of this Android port.

## Build

From the repository root, with Java 21 and an Android SDK installed:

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
