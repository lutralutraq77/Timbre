#!/usr/bin/env bash
# Builds the AppImage. Usage: SCREENS=folder bash rust/linux/build.sh OUT
# SCREENS comes from `COMPUTER=1 bash rust/ui/build.sh`. OUT gets the AppImage and latest-linux.yml, which
# tells installed copies about it. With TRIAL=1 the app has its own name and library, and no updates.
set -euo pipefail
out=$(realpath -m "$1") screens=$(realpath "${SCREENS:?made by rust/ui/build.sh}")
here=$(cd "$(dirname "$0")" && pwd)
target=${CARGO_TARGET_DIR:-$here/target}
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$here/Cargo.toml" | head -1)
id=io.github.lutralutraq77.timbre name=Timbre
if [ -n "${TRIAL:-}" ]; then export TIMBRE_TRIAL=1; id=$id.trial name="Timbre (trial)"; fi
[ -f "$screens/timbre-ui_bg.wasm" ] || { echo "There are no screens in $screens." >&2; exit 1; }
cargo build --locked --release --manifest-path "$here/Cargo.toml" --target-dir "$target"

# The small program at the start of every AppImage, which opens the rest. It needs no libfuse2.
runtime=${RUNTIME:-$target/runtime-x86_64}
sum=617aa77314d57c8b8e4fae9c3f0b35af7b30d5529cb69e98f64f92510ed98a46
[ -f "$runtime" ] || curl -fsSL -o "$runtime" https://github.com/AppImage/type2-runtime/releases/download/continuous/runtime-x86_64
echo "$sum  $runtime" | sha256sum -c --quiet || { echo "The AppImage runtime is another version. Check it, then change the sum in this script." >&2; exit 1; }

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
app=$work/app
mkdir -p "$app/usr/bin" "$app/usr/share/timbre" "$app/usr/share/applications" "$app/usr/share/icons/hicolor/512x512/apps" "$app/usr/share/doc/timbre"
cp "$target/release/timbre" "$app/usr/bin/"
cp -r "$screens" "$app/usr/share/timbre/screens"
cp "$here/app/AppRun" "$app/"
sed "s/^Name=.*/Name=$name/; s/io\.github\.lutralutraq77\.timbre$/$id/" "$here/app/timbre.desktop" > "$app/$id.desktop"
echo "X-AppImage-Version=$version" >> "$app/$id.desktop"
cp "$app/$id.desktop" "$app/usr/share/applications/"
cp "$here/../../assets/icon.png" "$app/$id.png"
cp "$app/$id.png" "$app/usr/share/icons/hicolor/512x512/apps/"
ln -s "$id.png" "$app/.DirIcon"
cp "$here/../../LICENSE" "$app/usr/share/doc/timbre/"
chmod -R u+rwX,go+rX,go-w "$app"

mkdir -p "$out"
file=Timbre-$version${TRIAL:+-trial}-x86_64.AppImage
mksquashfs "$app" "$work/app.squashfs" -root-owned -noappend -comp zstd -Xcompression-level 22 -b 1M -quiet -no-progress
cat "$runtime" "$work/app.squashfs" > "$out/$file"
chmod +x "$out/$file"
if [ -z "${TRIAL:-}" ]; then
    sum=$(openssl dgst -sha512 -binary "$out/$file" | base64 -w0) size=$(stat -c %s "$out/$file")
    printf 'version: %s\nfiles:\n  - url: %s\n    sha512: %s\n    size: %s\npath: %s\nsha512: %s\nreleaseDate: '"'%s'"'\n' "$version" "$file" "$sum" "$size" "$file" "$sum" "$(date -u +%Y-%m-%dT%H:%M:%S.000Z)" > "$out/latest-linux.yml"
fi
ls -l "$out/$file"
