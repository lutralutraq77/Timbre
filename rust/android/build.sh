#!/usr/bin/env bash
# Builds the Android app. Usage: ANDROID_HOME=... bash rust/android/build.sh OUT.apk [arm64|x86_64]
# Signing: a throwaway key in $HOME/.timbre/rusttest.keystore, made on first use.
# With REAL=20 it is Timbre itself, which installs over today's app and takes its library over. That needs
# Timbre's own key, where scripts/build-android.sh looks for it too. REAL holds the version code, NAME the version.
set -euo pipefail
out=$(realpath -m "$1") kind=${2:-arm64}
here=$(cd "$(dirname "$0")" && pwd)
ndk=$(ls -d "$ANDROID_HOME"/ndk/* | tail -1) tools=$(ls -d "$ANDROID_HOME"/build-tools/* | tail -1) jar=$(ls "$ANDROID_HOME"/platforms/*/android.jar | tail -1)
bin=$ndk/toolchains/llvm/prebuilt/linux-x86_64/bin
if [ "$kind" = arm64 ]; then target=aarch64-linux-android abi=arm64-v8a; else target=x86_64-linux-android abi=x86_64; fi
upper=$(echo "$target" | tr a-z- A-Z_) lower=${target//-/_}
export "CARGO_TARGET_${upper}_LINKER=$bin/${target}26-clang" "CC_$lower=$bin/${target}26-clang" "CXX_$lower=$bin/${target}26-clang++" "AR_$lower=$bin/llvm-ar"
export "BINDGEN_EXTRA_CLANG_ARGS_$lower=--sysroot=$ndk/toolchains/llvm/prebuilt/linux-x86_64/sysroot --target=${target}26"
export ANDROID_NDK_HOME=$ndk ANDROID_NDK_ROOT=$ndk ANDROID_NDK=$ndk
flags="-Clink-arg=-Wl,-z,max-page-size=16384"
# LAME asks the processor what it can do. On x86, the answer is in a library that Rust doesn't bring along.
[ "$kind" = arm64 ] || flags+=" -Clink-arg=$(ls "$ndk"/toolchains/llvm/prebuilt/linux-x86_64/lib/clang/*/lib/linux/libclang_rt.builtins-x86_64-android.a)"
export "CARGO_TARGET_${upper}_RUSTFLAGS=$flags"
work=$(mktemp -d)
target_dir=${CARGO_TARGET_DIR:-$here/core/target}
cargo build --release --manifest-path "$here/core/Cargo.toml" --target "$target" --target-dir "$target_dir" ${DEBUGGABLE:+--features emulator}
mkdir -p "$work/apk/lib/$abi" "$work/assets" "$work/classes"
cp "$target_dir/$target/release/libtimbre_android.so" "$work/apk/lib/$abi/"
cp -r "${SCREENS:?made by rust/ui/build.sh}" "$work/assets/screens"
cp -r "$here/app/res" "$work/res"
cp "$here/app/AndroidManifest.xml" "$work/"
real=()
if [ -n "${REAL:-}" ]; then
  package=io.github.lutralutraq77.timbre
  sed -i "s/$package\.rust/$package/" "$work/res/xml/shortcuts.xml"
  sed -i "s/android:label=\"Timbre Rust\"/android:label=\"Timbre\"/; s/android:versionCode=\"[0-9]*\"/android:versionCode=\"$REAL\"/; s/android:versionName=\"[^\"]*\"/android:versionName=\"${NAME:?such as 1.0.0}\"/" "$work/AndroidManifest.xml"
  real=(--rename-manifest-package "$package")
fi
"$tools/aapt2" compile --dir "$work/res" -o "$work/res.zip"
mkdir -p "$work/icon/drawable-nodpi"
cp "$here/../../assets/icon.png" "$work/icon/drawable-nodpi/app_icon.png"
"$tools/aapt2" compile --dir "$work/icon" -o "$work/icon.zip"
"$tools/aapt2" link -I "$jar" --manifest "$work/AndroidManifest.xml" ${real[@]+"${real[@]}"} -A "$work/assets" ${DEBUGGABLE:+--debug-mode} -o "$work/base.apk" "$work/res.zip" "$work/icon.zip" --java "$work"
javac -nowarn -source 11 -target 11 -classpath "$jar" -d "$work/classes" "$here"/app/src/timbre/*.java $(find "$work/io" -name R.java)
"$tools/d8" --release --min-api 26 --lib "$jar" --output "$work/apk" $(find "$work/classes" -name '*.class')
(cd "$work/apk" && zip -qr "$work/base.apk" .)
"$tools/zipalign" -f -p 4 "$work/base.apk" "$work/aligned.apk"
if [ -n "${REAL:-}" ]; then
  settings=${TIMBRE_SIGNING_PROPERTIES:-$HOME/.timbre/signing.properties}
  setting() { sed -n "s/^$1=//p" "$settings"; }
  store=$(setting storeFile) KS=$(setting storePassword) KP=$(setting keyPassword)
  [ -f "$store" ] || store=$(dirname "$settings")/$(basename "$store")
  export KS KP
  "$tools/apksigner" sign --ks "$store" --ks-key-alias "$(setting keyAlias)" --ks-pass env:KS --key-pass env:KP --out "$out" "$work/aligned.apk"
  ls -l "$out"
  exit
fi
key=$HOME/.timbre/rusttest.keystore
mkdir -p "$HOME/.timbre"
[ -f "$key" ] || keytool -genkeypair -keystore "$key" -storepass android -alias test -keyalg RSA -validity 10000 -dname CN=Test
"$tools/apksigner" sign --ks "$key" --ks-pass pass:android --out "$out" "$work/aligned.apk"
ls -l "$out"
