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
