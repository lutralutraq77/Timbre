## 2026-09-16 native Android preview built

User selected a Timbre-branded native N-Zik fork with a simpler interface.
`android/` retains native playback/search/download services, adds Timbre header
and settings landing page, and applies music-first defaults only once. Separate
package `io.github.lutralutraq77.timbre`; version 1.0.0-debug; minimum API24.
All 359 legacy source files were byte-verified unchanged against the supplied
archive. Original source/archive were not edited.

Gradle assembleDebug succeeded (8m24s), log test-output/timbre-android-build.log.
APK signature verified with apksigner (Android Debug certificate), label/package
and four native ABIs checked with aapt. Output is dist/android/Timbre-1.0.0-preview.apk
and /home/dan/Downloads/Timbre-1.0.0-preview.apk (150MiB), SHA256
cd0290f90b3e6d946cfe94c642132fdd136891baf648f8847321ce8af0603e62.
This is a debug-signed local preview, not tested on a phone. Automatic Timbre
Android updates are not connected. Preference-preservation unit test passed; evidence test-output/timbre-android-test.log. New local changes are not yet pushed to
GitHub; earlier remote commit/release publication blockers remain unchanged.

## 1.1.0 mobile theme and home feed

VersionCode2 retains the previous application ID and signing certificate. Custom
Dark/Paper palettes match laptop colours; a once-only preference upgrade enables
Home first, with native recommendations and shelves, without clearing library data.
Build and Timbre unit tests pass (timbre-android-theme-build.log). Opt-in live
TimbreHomeFeedTest passed without sign-in, 1 test / 0 skipped / 0 failures (2.65s).
APK identity and signature verified. Download: /home/dan/Downloads/Timbre-1.1.0-preview.apk.
SHA256 0fb9aea473d4df44d4a34f25168b6b7509885461386c0aec99aaba4083bd81e6.
No phone/emulator visual or playback test was performed. Native playback engine
is unchanged. Legacy359sourcefiles remain byte-identical to original archive.

## 1.1.1 Home performance follow-up

The previous Home loader requested the complete YouTube Music feed three times
(`return@repeat` did not break the loop). The replacement stops after success,
retries a failure once, and preserves cancellation. Home loads alongside auxiliary
feeds and publishes without a600ms display delay. Generic recommendation shelves
are separate keyed LazyColumn items, so distant shelves are not all composed at
once. Likes subscriptions are lifecycle-aware. Repeated visits during the same
load no longer queue another full refresh for identical settings.

Unit coverage: TimbreHomePerformanceTest (request count, failure recovery, bounded
retries, cancellation, shelf selection and keys). Actual Pixel9a frame timing is
not measured here; the APK still needs on-device validation.

## 2026-09-20 Android 1.2.2 mobile interaction update

Tap plays now; a 500 ms touch/pen hold opens Favourite, Play next, Enqueue,
playlist and Download actions. Movement/scroll cancels the hold and release cannot
start playback. Expanded mobile transport is centred with 80 px play/pause and
64 px skip targets. Mobile sleep presets, custom time, end-of-song/chapter and
Off use the native timer. Android Settings omit Keyboard and Navigation and
report saved audio bytes/count, unknown sizes and device free space. Saved audio
includes imports and downloads, with duplicate file references counted once.

Music uses a fixed Home/Downloads/Albums/Tracks/Artists bar; Artists is removed
from Android bottom navigation. Android top search appears only in Search.
Search shares its client bootstrap, starts after 250 ms (suggestions 120 ms),
caches up to 80 queries for five minutes and rejects stale responses. Artist
profiles load automatically; available artist IDs, album names and allowed image
URLs survive search/downloads, and album/detail templates render covers.

Validation: 116 JavaScript tests, syntax and isolated Electron integration pass.
Renderer checks cover tap/hold/scroll, favourites, timer, settings/storage,
artist/album covers, identical tab-bar geometry and centred enlarged controls.
Fixture search returns in about 280 ms and repeats without a second request;
this is not a live YouTube latency benchmark. Native build succeeds, with 21
unit tests (20 passed, one skipped). All four APK signatures match the existing
certificate; package/code9/version1.2.2-debug verified. Bundled JS/CSS/player
match source, ABI builds preserve universal payloads for their processors and
all native libraries remain losslessly compressed. ARM64 is 81943614 bytes,
ARMv7 82042587, x86-64 83855347, universal 112185766. APKs copied to Downloads.
No phone is connected; physical Android runtime remains unverified. The existing
desktop installation and real library are untouched.
Evidence: test-output/android-122-{unit,electron,build-final}.log and
android-122-verification.json. A sandbox EPERM on the asset-build subprocess was
resolved by running the JS checks outside the sandbox. The preview is prepared
for the previously authorized source push and android-v1.2.2 publication.

## 2026-09-20 Android 1.2.3 timer layout and performance

Move the mobile timer beside Favourite as a 44 px moon button, with an active
colour and accessible timer status. Remove its extra row (footer returns to 88 px).
Keep the full timer in expanded playback. Give the expanded panel symmetric
scrollbar gutters so play/pause is centred against the viewport, not shifted by
one scrollbar. Shared UI checks compare the play-button centre to screen centre.

Replace repeated album/book index searches and artist/library scans with indexed
single-pass grouping. Build track rows only on the visible Tracks/Downloads view,
reuse sorted tracks until inputs change, and paginate Downloads in 400-song
increments with Show more. All songs remain accessible. On this laptop a synthetic
20,000-track/4,000-album/2,000-artist benchmark (median of five measured runs after
warm-up) improved library grouping from 10207 ms to 253 ms. This is not a phone
frame-rate or live network benchmark. New 5,000-track regression covers indexes,
artist totals/covers and audiobook resume; UI coverage verifies paging, cached
sorting and skipping hidden track rows.

117 JavaScript tests and isolated shared-interface checks are required; native
build/test and APK verification logs use test-output/android-123-*. No physical
Android device is connected. Real user library/desktop installation unchanged.

Final 1.2.3 checks passed: 117 JS tests, isolated Electron UI integration and
21 native tests (20 pass, one skipped). Two overlapping interim builds corrupted
temporary KSP caches and failed; the subsequent single build regenerated the
cache and succeeded in 3m31s (android-123-build-complete.log). No source compiler
errors remain. Final APK/source assets and existing signature are verified.

## 2026-09-20 Android 1.2.4 compact timer and render caching

The compact sleep menu is absolutely anchored 8 px above the player, replacing a
fixed screen offset. Its moon button stays next to Favourite; narrower spacing
and a 36 px thumbnail prevent overlap with transport controls on small screens.
Checks cover 320x640, 360x740, 420x840, 600x700 and 740x520 viewports, including
resizing while the menu stays open. Expanded timer options remain available.

Library content React elements are reused across elapsed-time and sleep-countdown
updates. Playback view models are reused across elapsed-only changes, while time
labels/progress update independently. State changes, dimensions, data and player
revisions invalidate caches, including in-place queue edits. Synthetic 5,000-track
renderer checks measured about 6-10 ms for full view-model preparation versus
0.3 ms for cached progress updates on this laptop. Not a phone frame-time claim.
Regression checks verify favourites invalidate the cache and progress remains live.
117 JavaScript tests and isolated UI integration pass. Native tests and APK
verification are recorded under test-output/android-124-*. No physical phone test.

User also asked about longevity. Inspected native source: operation needs no
user-hosted server, but streaming depends on YouTube/InnerTubeX and remote player
config fallbacks. Updates are manual APK installs from GitHub. Preserve the current
signing key privately, source history and known-good releases; test extraction
updates before release. Current ZIP export contains audio only, not full playlist,
favourite/settings restore. A future full backup/restore feature is advisable.
No signing keys or real user library data were changed or uploaded.

Final 1.2.4 native build succeeded in 4m12s; 21 native tests (20 pass, one
skipped), 117 JS tests and the isolated UI suite pass. Compact timer screenshot:
test-output/android-124-compact-timer.png. No real-device runtime pass claimed.

## 2026-09-20 version 1.2.5 Android search and desktop refresh

Android uses a stable Search screen with inline suggestions/recent queries,
retained results while loading, inline error/retry, clear preserving focus,
local song/album/artist matches and touch-sized rows. Song controls are consolidated
behind the actions menu/hold; Save to library retained. Search does not switch
views or reopen the desktop overlay. Refocusing avoids duplicate requests, stale
responses are rejected, and action menus measure their height to fit the viewport.

Desktop version bumped to 1.2.5 with existing features retained. Update feed and
package repository use current Timbre name. Desktop Keyboard/Navigation/Discord
settings explicitly regression checked. Tests cover playback, queue, favourites,
playlists, chapters/resume/artwork, ZIP export, conversion, downloads and background
playback, as well as new Android search races, retry, clear and library matches.
117 JS tests pass. Source integration passes. Live packaged checks passed search,
streaming, recommendations, stream download and offline-cache playback. That run
later failed due to a test-only preload path using the writable test root; changed
to __dirname and included the fixture in package files for the final packaged run.
Final native build/signature/asset checks and packaged results recorded in
125-*.log and android-125-*.log. No connected physical Android device.
Desktop installation uses the existing installer with .previous rollback copy;
no forced restart or real-library migration. Library SHA256 recorded before work.

Final 1.2.5 verification: 117 JS tests, final packaged integration, and 21 native
tests (20 pass/one skipped). APK signatures, code12/version and shared assets match
source. Desktop updater SHA512 and packaged runtime dependencies verified. Desktop
AppImage installed via existing launcher, matching previous build retained as
Musical.AppImage.previous; real library SHA256 unchanged. Both platform artifacts
are in Downloads. Current running app was not forcibly restarted.
