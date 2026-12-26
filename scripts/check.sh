#!/usr/bin/env bash
# The one check for this project. Exit 0 means everything passed.
# Used by: you, Claude's Stop hook (.claude/settings.json) and CI (.github/workflows/checks.yml).
set -euo pipefail
cd "$(dirname "$0")/.."

npm run build-ui
npm run check
npm test

echo "All checks passed"
