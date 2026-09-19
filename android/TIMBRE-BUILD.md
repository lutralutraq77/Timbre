## Native Android preview

`android/` contains a separate Timbre-branded N-Zik application, with its native
playback services and search engine, simpler initial navigation and a compact
settings landing page. All native settings remain accessible under Advanced.
It uses a separate application ID, so it can coexist with the original N-Zik.
See `android/PROVENANCE.md` for upstream sources and module revisions.

Build with `bash scripts/build-android.sh` using Java 21 and Android SDK API 37
with build-tools 37. Set `JAVA_HOME` and `ANDROID_HOME` for your installations.
The script uses temporary Gradle/build directories and writes the debug-signed
preview to `dist/android/Timbre-1.1.0-preview.apk`. This preview does not have
a connected automatic-update feed. Desktop audiobook/export additions are
not automatically part of the native Android application.
