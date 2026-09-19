#!/usr/bin/env bash
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
export JAVA_HOME="${JAVA_HOME:-$root/.runtime/java}"
export ANDROID_HOME="${ANDROID_HOME:-/tmp/timbre-android-sdk}"
export GRADLE_USER_HOME="${GRADLE_USER_HOME:-/tmp/timbre-gradle}"
export TIMBRE_ANDROID_BUILD_DIR="${TIMBRE_ANDROID_BUILD_DIR:-/tmp/timbre-android-build}"
test -x "$JAVA_HOME/bin/java" || { echo 'Set JAVA_HOME to a Java 21 installation.' >&2; exit 1; }
test -d "$ANDROID_HOME/platforms" || { echo 'Set ANDROID_HOME to an installed Android SDK with API 37 and build-tools 37.' >&2; exit 1; }
cd "$root"
npm run build-ui
node scripts/build-android-ui.cjs
cd "$root/android"
./gradlew :ComposeN-Zik:assembleDebug :ComposeN-Zik:testDebugUnitTest \
  --tests 'app.n_zik.android.timbre.*' \
  --no-daemon --max-workers=4 -I timbre-build.init.gradle
mkdir -p "$root/dist/android"
apk=$(find "$TIMBRE_ANDROID_BUILD_DIR/_ComposeN-Zik/outputs/apk/debug" -maxdepth 1 -name '*.apk' -print -quit)
test -n "$apk" || { echo 'Gradle finished without producing an APK.' >&2; exit 1; }
version=$(sed -n 's/^nzikVersionName = "\(.*\)"/\1/p' gradle/libs.versions.toml)
test -n "$version"
cp "$apk" "$root/dist/android/Timbre-$version-preview.apk"
echo "Built $root/dist/android/Timbre-$version-preview.apk"
