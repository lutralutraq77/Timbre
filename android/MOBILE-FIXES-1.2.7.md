# Timbre Android 1.2.7 preview

Downloaded songs now have a **Delete download** action in the song menu. A confirmation explains that deleting removes the file and its library, favourites, playlist and queue entries. Imported audio cannot be deleted through this action. Failed deletion preserves the UI entries.

Repeated downloads reuse an existing downloaded file by its source video ID. Native download/delete operations are serialized, and completed-download metadata is persisted before returning to the interface. The UI blocks repeat download taps. Existing duplicate files are not automatically deleted.

Mobile autoplay now requests a YouTube Music radio playlist, including when the seed is a downloaded song with an original video ID. It parses radio items and falls back to independent music search or saved local music. Audiobooks are excluded. Queue filling deduplicates online/downloaded versions, ignores late end events after pause and guards duplicate end events during discovery.

## Validation

- 129 JavaScript tests and JavaScript syntax checks passed.
- Android native tests: 27 passed, 1 skipped, 0 failures.
- Mobile renderer test covers duplicate prevention, confirmation, cancellation, failure, deletion, persisted list cleanup and imported-file protection.
- Phone-width confirmation layout visually checked.
- Live YouTube Music radio request returned related songs.
- Android build succeeded: version code 14, version name 1.2.7-debug.
- Signing certificate matches the 1.2.6 preview, allowing installation as an update.
- No physical Android device was connected. Phone playback and locked-screen transitions remain unverified.

## Build and test

With Java 21, Android SDK API 37 and build-tools 37 installed:

```sh
npm ci
JAVA_HOME=/path/to/java ANDROID_HOME=/path/to/android-sdk GRADLE_USER_HOME=/path/to/gradle-cache bash scripts/build-android.sh
npm test
npm run check
node_modules/electron/dist/electron test/android-downloads-ui.cjs
```

APKs are written to `dist/android/`. The ARM64 APK is recommended for modern phones; ARMv7, x86_64 and universal APKs are also built. Install over the existing preview to preserve app data.
