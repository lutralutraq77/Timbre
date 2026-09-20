# Loading speed — 2026-09-16

- Added non-blocking startup of the JVM and the unchanged InnerTubeX `prewarm()` routine. Shared preparation is independent of foreground extraction, retries after failure and resets after engine restart.
- Restored song selection is resolved and buffered while remaining paused. No audio starts until the user presses Play; preload failures stay silent.
- Same three-song benchmark: baseline first extraction 2,207 ms plus 374 ms buffer; after preparation 317 ms plus 528 ms buffer. Remaining uncached extractions were 129–149 ms. Startup 344–473 ms. Preparation itself took 7,480 ms, now performed in the background; no claim that this work disappeared or that immediate cold clicks have the prepared timing.
- Evidence: `test-output/loading-baseline.json`, `loading-prepared.json`, `loading-engine-build.log`.
- Isolated Electron integration passed local audio/state restore, search, online playback, autoplay, seeking, and paused online restore/preload. Observed online start 542 ms, next-song transition 11 ms, prepared restored selection 76 ms. Evidence: `test-output/loading-online.log`, `loading-restored.json`.
- 64 JavaScript regression tests pass, plus syntax/build/whitespace checks. New tests cover preparation sharing, concurrent foreground extraction, retry/restart, paused preloading and offline preload failures. User library unchanged; reopen Musical to activate.

# Original N-Zik engine port — 2026-09-16

- Musical playback/download resolution now runs the same InnerTubeX **v0.6.0 Kotlin core** used by the supplied N-Zik archive. The commonMain/desktopMain source sets are compiled unchanged; all 148 vendored files match the release archive byte-for-byte. The original source/archive remain untouched.
- Private Temurin 21.0.12.1+1 runtime downloaded and SHA-256 verified. Gradle 9.7.1/Kotlin 2.4.10 builds succeeded; final build evidence: `test-output/engine-build-final.log`. `scripts/setup-engine.sh` and normal setup reproduce the runtime/build. No Android SDK is required.
- Adapted N-Zik's InnerTubeXPlayer host: same cipher service, remote player config, embedded-config fallback, token capabilities, AUTO audio quality and direct/bounded audio transport capabilities. Added private pipe IPC, process lifecycle/cancellation and bounded concurrency.
- N-Zik's original `po_token.html` is unchanged. Its WebView host is ported to a network-disabled, sandboxed Electron window. Direct live test minted distinct session/video tokens: `test-output/nzik-token-port.log`.
- Three-song engine probe passed audio buffering; InnerTubeX selected VISIONOS for all three. This probe did not exercise tokens, which were verified separately. Evidence: `test-output/innertubex-engine.log`.
- Ported failed-client memory (five minutes), cipher refresh clearing failures, up to three one-second media-recovery attempts, position restoration, and cancellation when pausing/stopping/switching songs. Added bounded range streaming for playback, seeking and downloads.
- Final isolated/muted Electron integration passed all search/suggestion checks, download cancellation, completed download/import, offline local playback, online playback, related autoplay, seeking and engine refresh at the same playback position. Evidence: `test-output/innertubex-final.log`. Recovery was explicitly invoked to exercise refresh/resume; unit tests exercise media-error-triggered recovery. The original live sign-in failure was not reproduced.
- First cold engine run: 3,947 ms to playback and 21 ms prebuffered transition (`innertubex-online.log`). Final combined run reused already resolved/downloaded music (320 ms start, 24 ms transition); its start is not a cold-extraction benchmark.
- 60 JavaScript regression tests across seven files pass, plus syntax checks, shell syntax and diff whitespace checks. Original upstream all-platform/API tests were not run; the library source was unchanged and the desktop build/integration were validated.
- Electron still supplies desktop audio decoding instead of Android ExoPlayer. yt-dlp remains only for link metadata/related-song discovery, never as a hidden playback fallback. Persistent upstream restrictions are still possible. Reopen Musical to load the port.
- Superseded bgutil helper was moved under ignored `test-output/superseded-token-helper`; it is no longer used or required by setup. User library was not modified by testing.

# Token-assisted playback — 2026-09-16

- Compared the supplied N-Zik source: its InnerTubeX playback uses Web BotGuard proof-of-origin tokens and client fallback. Musical now uses the yt-dlp recommended mobile-web + bgutil token-provider approach, with a bounded fallback to yt-dlp's current default clients for transient blocks or missing formats. Actual account/age restrictions remain explicit.
- Installed and pinned bgutil-ytdlp-pot-provider 2.0.0 in the private Python environment; matching GPL-3.0 source and locked Node dependencies are under vendor/. Setup builds the helper. Helper startup is shared; it runs on a random loopback port with a private random path, rejects browser-originated requests, stores tokens in memory, and exits when Musical disconnects.
- Direct checks verified token-bearing signed URLs and HTTP 206 audio for Pelota, Time (You and I), Never Gonna Give You Up, and Billie Jean.
- Initial integrated runs passed search, downloads, cancellation, offline downloaded-file playback and cold streaming, but failed next-song preloading. A separate Chromium preload timed out; a later same-URL comparison passed on both transports. Switched streaming to Node's stateless fetch. This does not establish that Chromium caused every reported interruption.
- Final full online Electron integration passed: local playback/state restore, live search, YouTube decoding (12,225 ms cold), related-song autoplay (16 ms prebuffered transition), and seeking beyond the buffer. Evidence: test-output/token-direct-playback.log. Download checks: test-output/token-playback.log (that earlier run subsequently failed preloading). Transport comparison: test-output/token-transport-comparison.log.
- All 53 regression tests across six files and syntax checks pass. New coverage includes token-client selection, bounded client fallback, missing-format handling, genuine account restrictions, helper sharing/restart/shutdown and missing helper failures.
- No account credentials or user library changes. The exact original intermittent sign-in response was not reproduced; persistent upstream restrictions remain possible. Reopen Musical to load the new backend.

# Sign-in interruption recovery — 2026-09-16

- The saved current track and following track both resolved successfully during diagnosis. The exact intermittent sign-in failure was not reproduced live. Installed yt-dlp 2026.8.19 matches the latest stable PyPI release checked today.
- Temporary bot checks, rate-limit responses, network failures and timeouts now receive one delayed retry. Actual account/age restrictions are not automatically retried. Messages distinguish service blocking from account requirements.
- Four new regression tests cover recovery shared by concurrent preload/playback, bounded retries, permanent restrictions, and shutdown during retry delay. Syntax checks and all five test files pass (47 individual tests).
- Isolated, muted Electron online integration passed: local playback/state, search, real YouTube decoding, related-song autoplay, prebuffered transition (17 ms), and seeking. Evidence: `test-output/signin-recovery.log`.
- Persistent upstream blocks remain possible. No login/cookie access added; user library untouched.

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

## 2026-09-16 faster N-Zik-style suggestions

Compared original OnlineSearch.kt and SearchSuggestions.kt read-only. Kept N-Zik's 200 ms suggestion debounce; now accepts a single character. Search client discovery starts in background at app startup and shares its request with foreground search. Renderer keeps bounded five-minute suggestion cache, so backspacing/repeated queries and refocus render immediately. Uncached refocus fetches completions. Parser supports renderer-level watch endpoints and canonical search endpoints; song slots are reserved so history cannot crowd out playable suggestions. Updating remote suggestions preserves keyboard selection. Existing automatic song results remain supported.

Syntax, regression tests (7 files), and isolated --smoke-test --search-smoke all pass. Final live run: new suggestions317ms including200ms debounce; cached suggestions0.2ms; typing through selected result769ms; repeated full search10ms. These are one-run network measurements, not guarantees or a phone comparison. Refocus, keyboard selection, rapid typing, clear, IME and Escape checked. Screenshot inspected; live song suggestions visible. Evidence: test-output/suggestions-fast.log, musical-suggestions.png. Original N-Zik and user library untouched. Reopen Musical for backend changes.

## 2026-09-16 self-updating package — local implementation installed, feed pending

User requested self updates, then asked whether background playback exists. Explained minimising keeps playing; closing still quits; no tray/background service added because it was a question, not authorization to implement that feature.

Implemented electron-updater6.8.9 + electron-builder26.15.3, version1.1.0 AppImage. Packaged Electron, private Java, compiled InnerTubeX, unchanged token HTML and checksum-pinned standalone yt-dlp2026.08.19. src/updates.cjs checks after15sec/every6hours, auto downloads stable newer releases, verifies SHA512 through upstream updater, installs on ordinary quit without restarting playback. UI status/manual check; credentials only main process, owner-only local token file or GH_TOKEN, no logs/raw server errors. scripts/connect-updates.cjs prompts for a hidden fine-grained read-only repo token and verifies access before storing. Source/smoke runs disable updater.

Built dist/Musical-1.1.0-x86_64.AppImage and latest-linux.yml; installed at ~/.local/opt/musical/Musical.AppImage. Existing source launcher and desktop entry now choose that AppImage. IMPORTANT: future source changes need rebuild/reinstall to reach the normal launcher; npm start explicitly remains development-source launch. User library checksum unchanged during installation. Existing running user app was not closed/restarted.

FEED NOT ACTIVE YET: update-feed.json conservatively points at PRIVATE lutralutraq77/Musical. No client credential connected, no new GitHub release published, new source/workflow NOT uploaded. Async user question asked private connection versus separate public releases repository; no answer by end of turn. Do not claim fully operational automatic delivery. Local .github/workflows/release.yml builds/publishes tagged releases with bundled runtimes + corresponding source, once source is uploaded and tag pushed. Remote main remains old version. Need user's hosting/access answer to finish service connection, then publish validated release. No repository privacy changes made.

Validation:72 unit tests (8 files), syntax/shell/diff checks pass. Real electron-updater local-feed integration rejected incorrect SHA512, downloaded valid AppImage, registered on-quit install, replaced a disposable file (inode changed and cached installer moved). Test fixtures cleaned. test-output/update-download-final.log. Source UI/search smoke pass(update-source-smoke.log). Actual AppImage smoke: local audio/persistence/ranges, live online start709ms, related25tracks/autoplay, buffered transition22ms and seek pass(update-packaged-final.log). Initial online song failed in update-packaged-smoke.log; subsequent identical full test passed, isolated packaged engine3songs passed(update-engine-smoke.log), so interpreted as transient remote failure, not guaranteed fixed. Packaged metadata helper --version verified. Screenshot reviewed. Source archive refreshed excluding dist, runtime/deps/build/test caches. Original Android source/archive unchanged.

## 2026-09-16 Timbre 1.2 interface and library features

Replaced the live renderer using the user-supplied Timbre HTML template, preserving its layout and Dark/Paper themes. Real library models replace the prototype catalogue. Added album/artist views, audiobook chapters and resume, folder browsing, sleep timers, custom CSS, audio output selection, cache controls, metadata, original/MP3/Opus export and ZIP library export. Existing online search, suggestions, downloads, favourites, playlists, queue, autoplay and the original InnerTubeX engine remain. Optional Last.fm authentication/scrobbling and Discord RPC have actual connection states; credentialed account integration has not been tested.

Source syntax checks and all 10 regression test files pass. Isolated source integration passes local playback and natural queue advance, theme and library persistence, menus, metadata, sleep timer, ZIP export, M4B chapter import/resume, real Opus conversion, live online suggestions/search/playback, completed offline cache and cached playback with Chromium networking disabled. Chromium-only network emulation does not disable the Node backend. Cache lookup precedes online extraction in the main process. Evidence: test-output/timbre-verified.log and timbre-release-unit.log. Dark, Paper and narrow screenshots captured; desktop views visually inspected. Export cancellation and cache eviction are tested in the unit suite.

Application/profile identity intentionally retains ~/.config/Musical to preserve existing libraries. App display/desktop/package name is Timbre. Original Android source/archive untouched. GitHub repository remains private; release publication and client update authentication must be verified separately. Linux audio import/export uses system ffmpeg/ffprobe.

Final Timbre AppImage integration passed (test-output/timbre-packaged-release.log), including online playback and cached playback. Installed Timbre 1.2.0 through npm run install-appimage. Real library SHA256 remains adb7876e3f37363a3cf01061bd420cd4bdeb837ac2678324067aa3a705dfdfa3. Existing running user app was not interrupted.

## 2026-09-16 discovery, artists, artwork and narrow player

Added a real Music discovery homepage with quick picks, mood filtering, related
tracks and saved-library shelves, plus dedicated Artists navigation. Discovery
uses an independent search channel so background loading does not cancel typed
searches. Expanded Now Playing renders the song artwork with fallback. Narrow
windows align the favourite button with transport controls and place a centered
full-width seek bar beneath them.

Validation: npm run check and 79 unit tests pass. Isolated source and final
AppImage integration pass local/online/cached playback, navigation, exports,
audiobook chapters and expanded artwork. Narrow player geometry checks assert
heart/play alignment and seek-bar centering/width. Screenshots visually inspected.
Evidence: test-output/timbre-home-unit-final.log, timbre-home-alignment.log,
timbre-home-packaged-final.log. No phone runtime claims apply to these tests.

## Expanded player queue

The expanded laptop player shows its full queue beneath the seek/transport area,
with artwork, current-song highlight, durations, direct play and remove controls.
Source integration verifies placement below progress, queue length, active row
and playback from a queue row. Screenshots inspected at1320x860. Syntax/unit
checks pass; source integration also passes online playback and existing library
features (test-output/timbre-queue-source.log). Packaged validation follows below.

## Cover search

Reproduced silence maphra missing from Song-filter results. Combined search returned
M1IZdScIFew as a musicCardShelfRenderer top match, which the old parser skipped.
Search now makes one unfiltered ranked request, reads the best-match card before
list rows, recognises uploader channels and deduplicates IDs. Regressions cover
card ranking, channel artist, duration, duplicates and absence of the Song filter.
Syntax/unit checks and full isolated online source integration pass, including
the exact MAPHRA cover as first result and the expanded queue (timbre-cover-source.log).
Live baseline: songs403ms, videos313ms, combined330ms; one-run network timings only.

Final AppImage integration passes the expanded queue, exact MAPHRA search, online/cached playback and existing features (test-output/timbre-queue-cover-packaged.log). Installed package matches build; library unchanged during installation.

## 2026-09-19 stream downloads, queue controls and Android preview

Desktop changes add current-song download buttons to both player views, reuse
completed offline-cache audio, and use the playback HTTP transport for uncached
downloads. Cached-file handles remain open across the save dialog to survive
cache eviction. Duplicate renderer requests are suppressed. Recommendations
share in-flight helper processes and a bounded five-minute cache; offline cache
jobs reserve their concurrency slot before disk lookup.

Quick picks and playable search suggestions now expose Add to queue; discovery,
search-result and library actions give confirmation while retaining current
playback. The desktop regression suite (11 test files) and syntax checks pass.
New tests cover recommendation coalescing/expiry/failure, cache concurrency,
format/byte preservation, cache eviction during save, and cancellation.

Source Electron integration passes with `--smoke-test --download-smoke
--background-smoke --disable-gpu`: actual save-dialog handling, cached stream
playback/download without interruption, local-library import, queue append,
exports, audiobook chapters, narrow layout, and hidden background playback.
Evidence: `test-output/stream-download-deterministic.log`. The download fixture
is confined to the isolated test profile. A live search/download run also passed
earlier this session; subsequent live runs encountered YouTube stream failures.
The deterministic result does not imply remote-service reliability.

Android 1.1.2 (code 4) builds successfully. Nine Timbre unit tests pass, including
bounded download workers and existing theme/home/default behavior. APK signature
verified with apksigner; package ID `io.github.lutralutraq77.timbre`, minimum API
24, target API 37. Evidence: `test-output/android-build-final.log` and Gradle test
results under `/tmp/timbre-android-build`. No Android device was connected, so
physical-device playback/download/UI behavior remains unverified. The native
port retains its existing Enqueue and download actions; desktop-only audiobook
and export features are not claimed as Android features.

Final packaged desktop integration also passes the deterministic download,
queue and background suite (`test-output/stream-download-packaged.log`). Existing
upstream Android files contain whitespace warnings; new desktop changes pass
`git diff --check`, and imported legacy Android code was not reformatted.

## Song menus and metadata efficiency (2026-09-19)

- Desktop right-click menu: Play next, Enqueue, Add to playlist; keyboard navigation,
  dismissal, viewport clamping and opaque themed background.
- Isolated Electron test exercises all three actions and verifies retained current
  playback plus playlist snapshot contents. Existing download, audiobook, ZIP,
  conversion, narrow-layout and background playback regressions are included.
- Metadata reads coalesce, cache by file stat signature and use at most two probes.
  Import processing retains input order. Unit tests cover invalidation, bounded
  concurrency, retries and isolated returned values.
- Android popup shortcuts retain original next/enqueue/playlist handlers. Song-row
  taps open the popup; explicit play controls remain available. Unit tests cover
  action order/identity and selection-mode tap precedence.
- Evidence: `test-output/queue-menu-complete-unit.log`,
  `test-output/queue-popup-desktop.log`, `test-output/queue-popup-packaged.log`,
  `test-output/queue-popup-android-final.log`.
- No connected Android device: runtime tap and playback behaviour is not physically
  verified. Full Android parity and experimental server sync remain outstanding.

## Popup-only mobile controls and menu downloads (2026-09-19)

Mobile Home hides inline play/queue buttons and a song tap opens the popup.
Desktop right-click Download uses the existing streamed download flow. The isolated
integration performs a real cached-stream save through that menu and verifies
playback continues. Android song/video menus expose reactive download, cancellation
and removal actions; inline song-row play/download buttons are removed. Logs:
`test-output/mobile-popup-{unit,desktop,android,package}.log`.
Physical Android runtime testing remains unavailable without a connected device.

## Shared desktop interface on Android (1.2.0 preview)

Android now launches DesktopActivity, hosting the same generated `timbre.js`,
`timbre.css` and `player.js` shipped by desktop. Asset bytes in the APK were
compared with desktop source. The Android bridge replaces Electron IPC and HTML
Audio with local Kotlin storage/file pickers, Media3 playback and the existing
native stream resolver. It does not require a PC or a hosted web application.

- JavaScript syntax checks and all 97 regression tests pass, including new bridge
  source-before-play ordering, chapter seek/events, cancellation and asset tests.
- Source Electron integration passes menus/mobile popup, real cached-stream
  download, ZIP export, M4B chapters/resume, Opus conversion, custom CSS, sleep
  timer and playback/queue advancement while the window is hidden.
- Android Gradle build and Timbre unit suite pass: 11 passed, one skipped.
- APK package ID remains `io.github.lutralutraq77.timbre`, code 7, version
  `1.2.0-debug`, min API 24, target API 37. It retains the existing debug signing
  certificate so earlier previews can be upgraded in place.
- Signature certificate SHA256:
  `a8d7610efa2f975035d0800322a2aa73405a5e2ecf772d63944cf288764e0f88`.

Evidence: `test-output/desktop-port-tests-final.log`,
`test-output/desktop-port-desktop.log`, `test-output/desktop-port-build-final.log`.

Runtime validation is incomplete. An API 35 emulator installed and started an
intermediate APK and exposed the Timbre WebView, but the host repeatedly crashed
with `KVM: entry failed, hardware error 0x0` before the full native playback suite
could run. Software emulation did not finish booting in the attempted window.
`node test/android-runtime.cjs` contains an isolated emulator-only test for the
next working environment; it has not passed here. No physical Android device was
connected. Build/unit results are not evidence that every native workflow works
on a phone; this release remains a preview.

Android platform differences are explicit in Settings/README: desktop Discord
IPC is unavailable, system file choosers replace desktop paths, notifications
replace the tray, and APK installation replaces AppImage updates. Native online
library/favourite/playlist records migrate without altering the original Room
schema; unavailable local file permissions require re-import. Personalized online
recommendations and PC library contents are not automatically synchronized.

## Desktop Discord presence service (2026-09-19)

Reviewed TIDAL Hi-Fi's Discord integration at
https://github.com/Mastermindzh/tidal-hifi/blob/b1326db2f257543d350e02ec20c8a00daf48261c/src/scripts/discord.ts
and Discord's official RPC documentation:
https://github.com/discord/discord-api-docs/blob/main/developers/topics/rpc.mdx.
Both apps use `@xhayper/discord-rpc` over local desktop IPC. Timbre now isolates
that lifecycle in `src/discord-presence.cjs`, observing playback snapshots from
the existing renderer/main-process bridge. This is an independent implementation;
TIDAL's application ID, branding and assets are not reused.

The service deduplicates steady playback, updates after seeks/duration discovery,
coalesces rapid changes to the latest snapshot and serializes sends with a 4.5s
minimum interval. Failed sends do not poison its cache. Discord restarts trigger
reconnection and replay of current presence. Startup failure retries every ten
seconds for five attempts, then once per minute while enabled. Disabling cancels
pending timers and invalidates late connections; disconnect clears activity.
Connection status is pushed to Settings. A saved application ID enables one-click
reconnection. Existing audiobook privacy, media artwork, listen links, paused
presence and Last.fm behavior are retained.

Syntax checks and 104 unit tests pass. Seven new lifecycle regressions cover
coalescing/seek/pause, newly known duration/privacy, reconnect/latest snapshot,
backoff/cancellation, late login completion, failed/slow sends and saved-ID reuse.
Evidence: `test-output/discord-architecture-tests.log`.
No live Discord account presence was posted in these tests. This computer has no
saved Timbre Discord application ID; a real application ID remains necessary for
initial setup. A shared bundled Timbre ID has not been supplied. Android still
has its explicit desktop-IPC limitation; no Android release was changed here.

## Android 1.2.1 checkpoint completion (2026-09-20)

- Fixed the artist image allowlist for the observed YouTube Music immersive header
  host `yt3.googleusercontent.com`, including renderer CSP and native image loading.
  Regression covers nested thumbnail parsing, persistence and rejection of lookalike
  hosts/HTTP. Live Rick Astley profile resolved its associated artist ID and downloaded
  a JPEG (HTTP 200, 192526 bytes). This uses YouTube Music's supplied biography,
  including any attribution it carries; there is no separate Wikipedia request.
- `npm run check` and 109 JavaScript tests pass (`android-121-unit.log`). Initial
  sandbox run could not spawn the bridge asset builder; unrestricted rerun passed.
- Isolated Electron integration passes (`android-121-electron.log`), with a real
  M4B fixture containing attached JPEG artwork and two chapters. FFmpeg extraction,
  rendered cover, chapter resume, Opus export, downloads and background queue pass.
- Android build and 19 native tests pass (18 passed, one skipped). Initial sandbox
  invocation could not initialize Gradle's local lock socket; unrestricted build
  succeeded. Tests cover notification/session attachment and native sleep expiry,
  pause, cancellation and end-of-chapter behavior.
- Native runtime remains unverified on a physical phone. Prior KVM emulator failure
  is not a passed runtime test. Desktop smoke does not prove Android file pickers,
  lock-screen controls or background service survival on a particular device.
- Final APK retains package/version code 8 and the existing debug certificate.
  Shared JS/CSS/player assets byte-match source in all four APKs.
- Final review found a zero-initialized Android bitmap sample size. Extracted
  bounded decoding into `DesktopArtwork`, initialized sampling to one and added
  native tests for small/large PNGs plus invalid/oversized input. Final native
  evidence: `test-output/android-121-size-final.log`.
- No ADB device was connected during the final check.

## Lossless APK size reduction (2026-09-20)

Enabled native-library ZIP compression and standalone ABI outputs, retaining the
universal APK. Updated Gradle output names and copy logic to select by ABI metadata.
The first split packaging run stalled because upstream output names collided; it
was terminated and the unique-name build succeeded. The first new bitmap test used
Robolectric's fake graphics; switching to native graphics verified real decoding.
Final result: 19 native tests, 18 passed, one skipped; zero failures/errors.

Against the 157647014-byte pre-compression build:

| APK | Bytes | Reduction |
| --- | ---: | ---: |
| Timbre-1.2.1-preview.apk | 111958882 | 29.0% |
| Timbre-1.2.1-x86_64-preview.apk | 83628459 | 47.0% |
| Timbre-1.2.1-arm64-v8a-preview.apk | 81716730 | 48.2% |
| Timbre-1.2.1-armeabi-v7a-preview.apk | 81815699 | 48.1% |

All 2905 non-signature/non-manifest universal entries are byte-identical to the
pre-compression APK. Each ABI build retains all non-native entries and identical
native binaries for that ABI (2876 entries each). No codecs, code, translations,
assets or resources were stripped. Native libraries use ZIP deflation and the
manifest enables extraction; compressed download size is not installed size.
All four signatures match the existing debug certificate, package and version
remain unchanged, and shared JS/CSS/player assets match the final source.
Evidence: `android-121-size-verification.json`, `android-121-signatures.log`,
`android-121-size-final.log`; helper: `test-output/verify-android-size.py`.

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
