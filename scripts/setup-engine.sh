#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")/.."
# Private, pinned runtime; does not change the system Java installation.
if [[ ! -x .runtime/java/bin/java ]]; then
  [[ $(uname -s) == Linux && $(uname -m) == x86_64 ]] || { echo 'This runtime bundle targets Linux x86_64.'; exit 1; }
  mkdir -p .runtime
  archive=$(mktemp .runtime/java-download.XXXXXX)
  stage=$(mktemp -d .runtime/java-stage.XXXXXX)
  trap 'rm -f "$archive"; rm -rf "$stage"' EXIT
  curl -fL --retry 2 'https://github.com/adoptium/temurin21-binaries/releases/download/jdk-21.0.12.1%2B1/OpenJDK21U-jdk_x64_linux_hotspot_21.0.12.1_1.tar.gz' -o "$archive"
  printf 'ce79869e1307ed8ee1e2baa86a412b1eb5b75d10a01006d788a6f968bcfaee94  %s\n' "$archive" | sha256sum -c -
  tar -xzf "$archive" -C "$stage" --strip-components=1
  mv -T "$stage" .runtime/java
fi
export JAVA_HOME="$PWD/.runtime/java"
(cd engine && ./gradlew installEngine --no-daemon)
