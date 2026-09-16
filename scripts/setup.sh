#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")/.."
command -v node >/dev/null || { echo 'Install nodejs and npm with pacman first.'; exit 1; }
python3 -m venv .venv
.venv/bin/python -m pip install -r requirements.txt
npm ci
node node_modules/electron/install.js
./scripts/setup-engine.sh
npm run check
npm test
npm run install-desktop
