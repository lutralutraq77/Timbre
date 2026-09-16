#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")/.."
installed="$HOME/.local/opt/musical/Musical.AppImage"
if [[ -x "$installed" ]]; then
  exec "$installed" "$@"
fi
exec ./node_modules/electron/dist/electron . "$@"
