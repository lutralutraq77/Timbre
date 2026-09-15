# Musical validation — 2026-09-15

## Search and downloads completed

- `npm run check` and all 43 regression tests pass (five test files).
- Electron search now uses Node's stateless fetch client, avoiding the Chromium consent-page bootstrap failure while still discovering the current music client version.
- Live suggestions, arrow selection, automatic search, rapid typing, clearing, IME composition, Escape, and cached searches passed.
- Cold suggestions plus keyboard-selected results took 2,443 ms including debounce in the final run; cached search with rendering took 14 ms.
- Native save-dialog cancellation and cancelling an active transfer through the UI passed; partial files were removed and cancelled songs were not imported.
- The real download button saved audio and imported it into Local music. Playback passed with the Electron session's networking disabled.
- Shutdown now aborts downloads and awaits their handlers so partial-file cleanup finishes before window destruction. Cleanup is covered by unit and live cancellation checks; closing during a download was inspected in code, not separately exercised in the GUI.
- The full online regression passed: cold audio start 4,587 ms, prebuffered transition 23 ms, related-song continuation and seeking beyond the buffer.
- Inspected suggestions and download screenshots; no layout problems found.

Evidence: `test-output/search-download-test.log` (full online regression), `test-output/search-download-final.log` (active cancellation and offline playback).

## Loading performance update

33 regression tests now cover the player, backend, and audio start buffer. All pass. New checks verify shared stream extraction, preloading the next shuffle/autoplay choice, retrying prefetch failures, refreshing aged preloads, exact byte ranges across the buffer boundary, bounded memory, and delivering buffered bytes before a delayed network response.

Live Electron integration passed again with the buffering implementation:

- Cold YouTube playback start: **3,585 ms**.
- Prebuffered natural online transition, measured from `ended` to `playing`: **18 ms**.
- The following track played and seeking past the buffered start succeeded.

These are observed timings from this laptop and connection, not universal latency guarantees. The baseline stream extraction alone measured 3,353 ms and 4,466 ms for two uncached songs. Raw integration output is in `test-output/performance-test.log`, and the measured transition is in `test-output/performance.json`.

Tested on this Arch Linux laptop with Electron 44.3.0.

## Passed

- JavaScript syntax checks for the app, scripts, and tests.
- 13 playback state-machine tests and 3 backend validation tests.
- Electron renderer sandbox: no Node `require` exposed.
- Real local WAV decoding and playback progress.
- Automatic transition when a local track ends.
- Pause/resume, favourites, playlist creation and membership.
- Save/reload of favourites, playlists, and queue; restored playback stays paused.
- Resuming the restored queue resolves fresh media URLs.
- Partial-content requests for seeking, and rejection of out-of-range requests.
- Private source files cannot be fetched through the UI protocol.
- Live YouTube music search.
- Real YouTube audio extraction, decoding, and playback, muted during testing.
- Related-song lookup returned 25 tracks.
- A **single online song** automatically extended its queue and started a different related song at its natural end (seeking close to the end accelerated this check).
- Application-menu desktop entry validation.
- Visual inspection of home, local library, and search/queue screenshots.

Screenshots are in `test-output/`. Tests use their own profile and synthetic local audio files, leaving the user's Musical library untouched. Exact test commands and fixture generation are in `README.md`.

The runtime logged an unavailable VAAPI hardware video acceleration driver. Audio playback and all integration assertions still passed; Musical does not render video.

Online availability depends on YouTube. These live tests establish that streaming worked on this laptop at verification time; sign-in, geographic restrictions, and future upstream changes may affect individual tracks.
