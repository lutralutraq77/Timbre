#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")/.."
./scripts/setup-engine.sh
mkdir -p .runtime/tools
# Standalone metadata helper includes Python and dependencies, so the AppImage
# does not depend on a build-machine virtual environment.
if ! echo '58162f9bfdc27458ea47bfcb311cf47028f17d8154a8bf7d689861d46399230a  .runtime/tools/yt-dlp' | sha256sum -c --status; then
  curl -fL --retry 2 https://github.com/yt-dlp/yt-dlp/releases/download/2026.08.19/yt-dlp_linux -o .runtime/tools/yt-dlp.part
  echo '58162f9bfdc27458ea47bfcb311cf47028f17d8154a8bf7d689861d46399230a  .runtime/tools/yt-dlp.part' | sha256sum -c -
  chmod 755 .runtime/tools/yt-dlp.part
  mv .runtime/tools/yt-dlp.part .runtime/tools/yt-dlp
fi
npm run check
npm test
