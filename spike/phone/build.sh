#!/usr/bin/env bash
# Builds the test app. Usage: ANDROID_HOME=... bash spike/phone/build.sh OUT.apk [arm64|x86_64]
# Signing: a throwaway key in $HOME/.timbre/rusttest.keystore, made on first use.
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
export "CARGO_TARGET_${upper}_RUSTFLAGS=-Clink-arg=-Wl,-z,max-page-size=16384"
work=$(mktemp -d)
target_dir=${CARGO_TARGET_DIR:-$here/core/target}
cargo build --release --manifest-path "$here/core/Cargo.toml" --target "$target" --target-dir "$target_dir"
mkdir -p "$work/apk/lib/$abi" "$work/assets" "$work/classes"
cp "$target_dir/$target/release/libphone_test.so" "$work/apk/lib/$abi/"
cp "$here/songs.txt" "$work/assets/"
[ -z "${SCREENS:-}" ] || cp -r "$SCREENS" "$work/assets/screens"   # made by ../screens/build.sh
"$tools/aapt2" compile --dir "$here/app/res" -o "$work/res.zip"
"$tools/aapt2" link -I "$jar" --manifest "$here/app/AndroidManifest.xml" -A "$work/assets" ${DEBUGGABLE:+--debug-mode} -o "$work/base.apk" "$work/res.zip" --java "$work"
javac -nowarn -source 11 -target 11 -classpath "$jar" -d "$work/classes" "$here"/app/src/test/timbre/*.java
"$tools/d8" --release --min-api 26 --lib "$jar" --output "$work/apk" $(find "$work/classes" -name '*.class')
(cd "$work/apk" && zip -qr "$work/base.apk" .)
"$tools/zipalign" -f -p 4 "$work/base.apk" "$work/aligned.apk"
key=$HOME/.timbre/rusttest.keystore
mkdir -p "$HOME/.timbre"
[ -f "$key" ] || keytool -genkeypair -keystore "$key" -storepass android -alias test -keyalg RSA -validity 10000 -dname CN=Test
"$tools/apksigner" sign --ks "$key" --ks-pass pass:android --out "$out" "$work/aligned.apk"
ls -l "$out"
