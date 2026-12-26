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
Mobile song taps play immediately. Hold a song for Favourite, Play next, Enqueue,
Add to playlist and Download. Online library records, favourites and playlists migrate on first
launch; existing on-device records retain MediaStore references. Original native
Room data remains intact. Re-import files if Android no longer grants access.

Platform differences: Android shares files through its chooser, updates through
APK installation, and uses notifications instead of a desktop tray. Discord's
local desktop IPC cannot operate on Android; its settings and bridge actions are removed.
The shared interface does not imply identical personalized recommendations or
automatic PC-library synchronization. Experimental metadata sync remains separate.

## Unreleased

The next online song is fetched while the current one plays, as on the desktop. Before,
Android skipped that fetch whenever the current song was still being saved, and a queued
song ignored its fetched copy, so every song change depended on the network at that moment.
With the screen off that could stop autoplay. `DesktopSongSource` now picks the copy when
the song starts.

A song that does not arrive no longer keeps the lock screen on "buffering" for minutes. The
player itself only gave up on silent audio after ten minutes. The stream resolver, the player
and the interface each tried again, which added up to eight tries for one song. Now:

- What is left of a song always plays (`SongLoadControl`). After a gap in its last two seconds,
  the player used to wait for the next song first. If that did not load, the ten minutes passed
  without an error.
- When YouTube refuses a song, autoplay moves on at once (`refusedByYouTube`).
- When the server refuses a song's address, the next one comes from another of YouTube's apps, as
  on the desktop (`desktopStreamRefused`). Before, the same app was asked every time. If the others
  cannot play the song, that app gets another chance (`withoutFailedClients`). A song that the
  player has begun to read stays with its app, because another one can give a different file.
- A song that receives nothing for 30 seconds counts as failed, or for 60 seconds while YouTube
  is still asked where it is (`DesktopSilence`). Autoplay then moves on if the next song is
  ready, and otherwise tries once more if there is time. A copy of the silent song that has
  arrived in the meantime is played instead.
- If the next song or new recommendations cannot be fetched, that is tried again while the
  current song plays, five times over more than two minutes.
- The copy of the next song stays when room is made for the current one. The oldest copies are
  removed first, and that could be the one about to play (`DesktopStorage.warm`).
- When YouTube has no address for the next song, the player itself no longer asks every five
  seconds until its turn comes, but every 30 seconds, and only once if YouTube refuses the song
  (`SongErrors`). An app that sends too many requests is shut out for a while.
- A song that stopped halfway goes on where it stopped, also when the first new address fails too.
  Before, the second try started it from the beginning.
- Without a connection, autoplay goes on with a next song that is saved or already fetched after
  ten seconds. Otherwise it still waits up to ten minutes.
- While a saved song plays, the player looks for the next one at least 30 seconds ahead. Before,
  that could be one second.
- Next on the lock screen also works while a failed song is being tried again, and Play after a
  song was given up.

## 1.0.1

Music keeps going with the app in the background. Android WebView freezes a hidden page
after a minute or more. A frozen page ignores timers and events, so it missed every song
change, and a song that ended or failed was never followed by the next one: the shared
interface still handles failed songs, new recommendations and audiobook chapters. Player
events now reach it even when frozen (`Emitter` in `desktop/preload.js`). During playback the page now stays active (`DesktopWebView`), and the
service stays in the foreground with the processor awake between songs (`DesktopHandover`).
Android 12 and later do not let a background app return to the foreground by itself.

A song reached by autoplay is retried three times and then skipped. After four songs fail
in a row, playback stops. Without a connection it waits up to ten minutes. A missing local
file no longer removes the rest of the prepared queue. Wi-Fi stays awake while streaming.

The version code is 18. It installs over 1.0.0 and keeps its data.

## 1.0.0

Version numbers restart at 1.0.0, and the app has a new signing key. Android cannot
update an app across signing keys, so uninstall any earlier Timbre (1.1.x to 1.2.9)
before installing. Uninstalling deletes its library, playlists and downloads.
The internal version code keeps rising (17 here), and must rise in every release.

This version has the redesigned shared interface. Music folder rescans, tag editing,
duplicate and damage checks, and Internet Archive and SoundCloud search are desktop only.

### Signing

`scripts/build-android.sh` signs with the key described by
`~/.timbre/signing.properties` (or the file named in `TIMBRE_SIGNING_PROPERTIES`):
`storeFile` (relative to that file), `storePassword`, `keyAlias` and `keyPassword`.
Keep both files backed up and out of the repository. Without them, installed copies
can never be updated. Certificate SHA-256:
`c768e210740244a23a21a7a51d4acb6a1b277338cd76f2625bd65dc9b502cdf0`.
`TIMBRE_ANDROID_VARIANT=debug` builds do not need the key.

## 1.2.8 mainline

Prepared music queues now live in ExoPlayer in the Android service. Natural song
transitions no longer need the WebView to receive an `ended` event and issue a
new play command. Queue edits, repeat, shuffle and sleep-at-end update the native
queue; transition events update the interface without reopening the playing song.
Autoplay recommendation discovery still uses the shared JavaScript client (see 1.0.1
for how it keeps running in the background). Audiobook chapter handling keeps its existing path.

The build script now defaults to the non-debuggable `minified` variant with R8
code optimization and resource shrinking. APK filenames use `optimized`.
`TIMBRE_ANDROID_VARIANT=debug bash scripts/build-android.sh` retains the debug
build for development. The existing signing identity is retained for upgrades;
non-debuggable describes the APK, not a replacement signing key. No automatic
APK updater is enabled. Install the new APK over the previous version.

## 1.2.5 preview

Android Search stays on one screen with inline suggestions/recent queries and
roomier song rows. Results remain visible while a new request loads; errors have
an inline retry. Clear search preserves input focus, and refocusing does not
restart a request. Saved songs, albums and artists stay searchable. Song actions
(including Save, Download and Favourite) are available from the row menu or hold.
Late responses cannot replace newer results, and menus fit inside the viewport.

## 1.2.4 preview

The compact sleep menu stays anchored above the player at different window sizes.
Playback progress and sleep countdown reuse the library view instead of rebuilding
it each second. Track, queue, favourite and navigation changes refresh normally.

## 1.2.3 preview

Mobile sleep timer is a moon button next to Favourite. Expanded play/pause is
centred including scrollbar space. Large-library grouping uses indexed passes;
hidden track screens skip row creation, sorting is cached and Downloads uses
400-song pages with Show more. All timer choices and song access remain available.

## 1.2.2 preview

The Music section has a fixed tab bar for Home, Downloads, Albums, Tracks and
Artists. Artists stays inside Music; the duplicate bottom item is removed.
Search appears only on the Search screen on Android, starts after 250 ms of idle
typing, and reuses recent results without another request. Artist profiles load
automatically; search and downloads preserve available album names and covers.

Mobile playback has a visible sleep timer and larger, centred expanded-player
controls. Android Settings omit Keyboard and Navigation and include saved-song
storage usage (downloaded and imported audio), unknown-size counts and free space.
ABI-specific builds keep all features while avoiding other processors' binaries.
Native physical-device validation is still outstanding.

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
optimized APK and runs `app.n_zik.android.timbre.*` unit tests. It writes the APK under
`dist/android/` and takes its version from `gradle/libs.versions.toml`.
The unsuffixed APK is universal. `-arm64-v8a-` is for 64-bit ARM devices,
`-armeabi-v7a-` is for 32-bit ARM Android, and `-x86_64-` is for x86-64 devices.
Each processor-specific APK is standalone and includes all app features; install
only the APK matching the device, or use universal when unsure. Native libraries
are losslessly compressed in the APK and extracted by Android during installation.
This reduces download size, not the extracted native-library size. No codecs,
conversion support, languages or shared-interface resources are removed.

N-Zik's original screens, home-screen widgets, Android Auto service and media-button
receiver stay in the source but are not in the manifest, because they drive N-Zik's
separate player rather than Timbre's. R8 then drops their code and resources from
release builds, which halves the APK. Adding any of them back to the manifest brings
its code back too.
`TIMBRE_ANDROID_BUILD_DIR` controls intermediate output (default `/tmp/timbre-android-build`).
Gradle's SDK location must agree with `ANDROID_HOME`; remove a stale ignored
`android/local.properties` or update its `sdk.dir` value.

## 1.2.1 lock screen, sleep timer and metadata

- MediaStyle notification uses the native media-session token with artwork,
  previous/play-pause/next controls, playback state and chapter-relative seeking.
- Sleep presets, custom minutes and end-of-song/chapter mode run in the Android
  service. Countdown measures listening time and freezes while paused.
- M4A/M4B artwork comes from embedded file metadata. Existing imports have a
  “Load artwork from book file” action; chapter IDs and resume positions stay intact.
- Artist details follow the song's YouTube Music artist profile, including its
  image and supplied biography. No separate artist-name or book-cover lookup.
- Downloads shows saved local songs, including imports and older downloads.
- Android no longer exposes Discord settings or connection bridge methods.

JavaScript regressions, isolated desktop-interface integration and native unit
checks pass. A live artist-profile image fetch succeeds. Android lock-screen and
file-import behavior still require physical-device verification; this remains a
debug-signed preview, without automatic APK updates.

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

## Keeping Timbre working

Retain repository history, known-good APKs and a private backup of the existing
signing keystore. Updates must preserve the package and compatible signing identity.
The current build retains the historical local Android debug signing identity. Never publish
its private key. Android updates are manual APK installs from the GitHub releases.

Streaming depends on YouTube and the InnerTubeX resolver, including remote player
configuration fallbacks. Periodically review upstream fixes, run the test suite
and test streaming/downloads/background playback on Android before shipping an
upgrade. Pin dependency versions until an upgrade is verified. Timbre does not
need a PC or user-hosted server for normal Android operation.

Keep independent copies of downloaded audio. ZIP export currently exports audio;
it is not a full backup/restore of favourites, playlists, settings and resume state.
Do not uninstall or clear application data as an update procedure.
