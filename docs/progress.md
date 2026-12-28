# Progress of Timbre in Rust

Follows the user's nine-step **project build workflow** (the `project-build-workflow` skill).

**Size: Full**, because the app has many features. Assumed, to be confirmed with the brief: only the user will use it and it holds no sensitive data, so one Final check replaces steps 7 and 8. Choose again if that changes.

## Steps

| Step | State |
| --- | --- |
| 1. Brief and risk test | open: third draft of the brief, Android first, waiting for approval; risk test not started |
| 2. Mock-up | open |
| 3. Refine the front end | open |
| 4. Spec outline | open |
| 5. Check the spec against the front end | open |
| 6. Build one feature at a time | open |
| Final check | open |
| 9. Learn and plan the next round | open |

## Risk test, after the brief is approved

For the Android app. The first three need the user's phone.

1. The engine on a phone: does it play at least as many songs as the present app? Open
2. Sound from the Rust core with the screen off: does music go from song to song, without a gap? Open
3. Timbre's present screens on top of the Rust core: how much memory and space does that take next to the present app? Open
4. The present phone library opens without loss, tried on a copy. Open

What a first look at the building blocks found on 28 December 2026, as reported with the spec draft (https://claude.ai/artifact/XTzowZZurU2m7PLXhcQvtY). Nothing has run on a phone yet:

- The engine needs two fixes in Music Galaxy before it can work on Android: the bindgen option of `rquickjs`, and another way to check certificates (`rustls-platform-verifier`), for RustyPipe too.
- Test 4 needs a small release of the present app that saves a full backup. An app installed beside it can't read its files, and its ZIP export holds only audio.
- Sound (`symphonia`, `libopus`, `cpal`) builds for 64-bit phones. In a WebM file it landed up to 5 seconds late when jumping, so the app has to correct that. HE-AAC, gapless M4A and WebM, and M4B chapters are missing.
- The low-delay sound output needs Android 8.0. The user's phone and its Android version are still unknown.

## Approvals

- The brief: open
- The design: open
- The checked spec: open
- Each feature: open
- The release: open
