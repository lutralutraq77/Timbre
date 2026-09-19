# Delivery order

The user approved this order on 2026-09-19. Items below are requirements, not
claims of completion.

## 1. Desktop and Android release

- Finish and verify Play next and Enqueue: desktop right-click menu and Android
  song popup, preserving the current song and queue behaviour.
- Retain streamed-song downloads and existing functionality while improving
  backend efficiency.
- Publish the completed menu correction as its own preview, following the user's
  request to finish the missing menu. Complete Android desktop equivalence next.
  The 1.2.0 preview now bundles the actual desktop interface and supplies Android
  playback/storage/export adapters. Native runtime validation remains incomplete
  because of host emulator failures; verify on a working device before claiming
  complete functional parity. See VALIDATION.md for the remaining platform limits.
- Verify builds and regression tests, disclose unavailable device testing, push
  source to Timbre and publish the corresponding APK with checksums.

## 2. Experimental metadata and progress sync

Start only after item 1 is complete. The user initially requested discussion only,
then explicitly authorized a test implementation on a different branch.

- Branch from the completed release as `feat/metadata-progress-sync`.
- Implement central-server sync for library metadata, favourites, playlists and
  listening/audiobook progress. Do not transfer audio files.
- Keep playback queues and device-specific settings local.
- Work offline; persist pending changes and exchange them after reconnection.
- Use stable entity and operation IDs, server revisions and idempotent retries.
- Merge independent additions; retain deletion records to prevent resurrection.
- Preserve recoverable conflicting progress, including deliberate rewinds.
- Test two clients, offline edits, interrupted requests, duplicates, deletions
  and progress conflicts before publishing.
- Push this branch separately from main. Label its APK and server instructions
  experimental; do not merge it into the regular release automatically.
- No central server has been selected or deployed. Implement a configurable
  endpoint and local integration-test server first; deployment needs a specified
  host and credentials.
