## Building Timbre for Android

Use Java 21 and an Android SDK with API 37 and build-tools 37. Set `JAVA_HOME` and
`ANDROID_HOME`, put the release key in `~/.timbre/` (see "Signing" in
`android/README-TIMBRE.md`), then run `npm ci` and `bash scripts/build-android.sh`.
Optimized APKs (universal and one per processor type) are written to `dist/android/`.
`TIMBRE_ANDROID_VARIANT=debug` makes a development build without the release key.

Raise `nzikVersionCode` and set `nzikVersionName` in `android/gradle/libs.versions.toml`
for each release. See `android/PROVENANCE.md` for upstream sources.
