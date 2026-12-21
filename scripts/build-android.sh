#!/usr/bin/env bash
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
export JAVA_HOME="${JAVA_HOME:-$root/.runtime/java}"
export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Timbre-Sdk}"
export GRADLE_USER_HOME="${GRADLE_USER_HOME:-$HOME/.gradle}"
export TIMBRE_ANDROID_BUILD_DIR="${TIMBRE_ANDROID_BUILD_DIR:-/tmp/timbre-android-build}"
variant="${TIMBRE_ANDROID_VARIANT:-minified}"
case "$variant" in
  minified) task=Minified; label=optimized ;;
  debug) task=Debug; label=preview ;;
  *) echo 'TIMBRE_ANDROID_VARIANT must be minified or debug.' >&2; exit 1 ;;
esac
test -x "$JAVA_HOME/bin/java" || { echo 'Set JAVA_HOME to a Java 21 installation.' >&2; exit 1; }
test -d "$ANDROID_HOME/platforms" || { echo 'Set ANDROID_HOME to an installed Android SDK with API 37 and build-tools 37.' >&2; exit 1; }
signing="${TIMBRE_SIGNING_PROPERTIES:-$HOME/.timbre/signing.properties}"
if [ "$variant" = minified ] && [ ! -f "$signing" ]; then
  echo "Missing release key: $signing (see android/README-TIMBRE.md). Use TIMBRE_ANDROID_VARIANT=debug for a development build." >&2; exit 1
fi
cd "$root"
npm run build-ui
node scripts/build-android-ui.cjs
cd "$root/android"
./gradlew ":ComposeN-Zik:assemble$task" :ComposeN-Zik:testDebugUnitTest \
  --tests 'app.n_zik.android.timbre.*' \
  --no-daemon --max-workers=4 -I timbre-build.init.gradle
mkdir -p "$root/dist/android"
version=$(sed -n 's/^nzikVersionName = "\(.*\)"/\1/p' gradle/libs.versions.toml)
test -n "$version"
# Select by Gradle metadata, never by directory order (which could pick a stale APK).
python3 "$root/scripts/copy-android-apks.py" \
  "$TIMBRE_ANDROID_BUILD_DIR/_ComposeN-Zik/outputs/apk/$variant/output-metadata.json" \
  "$root/dist/android" "$version" "$label"
