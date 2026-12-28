# Progress of Timbre in Rust

Follows the user's nine-step **project build workflow** (the `project-build-workflow` skill).

**Size: Full**, because the app has many features. Only the user will use it and it holds no sensitive data, so one Final check replaces steps 7 and 8. Choose again if that changes.

## Steps

| Step | State |
| --- | --- |
| 1. Brief and risk test | open: brief approved, risk test under way |
| 2. Mock-up | open |
| 3. Refine the front end | open |
| 4. Spec outline | open |
| 5. Check the spec against the front end | open |
| 6. Build one feature at a time | open |
| Final check | open |
| 9. Learn and plan the next round | open |

## Risk test, after the brief is approved

For the Android app. The first three need the user's phone. The app for tests 1 and 2 is in `spike/phone`. In an emulator, local songs went on from one to the next with the screen off, without a gap, past a missing file, and the lock screen's buttons worked.

1. The engine on a phone: does it play at least as many songs as the present app? Open
2. Sound from the Rust core with the screen off: does music go from song to song, without a gap? Open
3. A real Timbre screen written in Rust (Dioxus, drawn by the web view): does it look the same, scroll smoothly and take typing, and how much memory and space does it take next to the present app? On a computer: yes, the same pixel for pixel, at 60 frames a second with 10,000 songs (`spike/screens`). On the phone: open
4. The present phone library opens without loss, tried on a copy. Open

What a first look at the building blocks found on 28 December 2026, as reported with the spec draft (https://claude.ai/artifact/XTzowZZurU2m7PLXhcQvtY). Nothing has run on a real phone yet:

- The engine works on Android without changes, tried in an emulator up to the audio itself, which the cloud may not fetch. The app switches on `rquickjs`'s `bindgen` option and points `SSL_CERT_DIR` to Android's certificates.
- Test 4 needs a small release of the present app that saves a full backup. An app installed beside it can't read its files, and its ZIP export holds only audio.
- Sound (`symphonia`, `libopus`, `cpal`) builds for 64-bit phones. In a WebM file it landed up to 5 seconds late when jumping, so the app has to correct that. HE-AAC, gapless M4A and WebM, and M4B chapters are missing.
- The low-delay sound output needs Android 8.0. The user has a Pixel 9a, which came with Android 15.

## Approvals

- The brief: 28 December 2026, Android first and the computer app later. Changed afterwards (screens in Rust): open
- The design: open
- The checked spec: open
- Each feature: open
- The release: open
