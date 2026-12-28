# Progress of Timbre in Rust

Follows the user's nine-step **project build workflow** (the `project-build-workflow` skill).

**Size: Full**, because the app has many features. Only the user will use it and it holds no sensitive data, so one Final check replaces steps 7 and 8. Choose again if that changes.

## Steps

| Step | State |
| --- | --- |
| 1. Brief and risk test | open: brief approved, risk test under way on the phone |
| 2. Mock-up | done: every screen of the phone app is written in Rust (`rust/ui`) |
| 3. Refine the front end | done |
| 4. Spec outline | done: [spec.md](spec.md) |
| 5. Check the spec against the front end | open: checked, nine questions wait for the user in [contradictions.md](contradictions.md) |
| 6. Build one feature at a time | open |
| 6b. The Linux app, all seven pieces in [STATUS.md](STATUS.md) | open: built and checked, waits for the user's try |
| Final check | open |
| 9. Learn and plan the next round | open |

## Risk test, after the brief is approved

For the Android app. The first three need the user's phone. The app for tests 1 and 2 was in `spike/phone` (removed after the tests, last in commit 850cf57). In an emulator, local songs went on from one to the next with the screen off, without a gap, past a missing file, and the lock screen's buttons worked.

1. The engine on a phone: does it play at least as many songs as the present app? 90 of 100, in three runs, with the same 10 missing: YouTube calls nine unavailable and asks for a sign-in for one. Typically 0.31 s to the first sound data. The present app on the same phone: open
2. Sound from the Rust core with the screen off: does music go from song to song, without a gap? **Yes**, on the Pixel 9a with app 0.4: three whole songs in a row (277, 204 and 397 s) with 0.00 s of gaps, every change of song with the screen off, and 5.5 minutes of a fourth. In three earlier runs with app 0.2, song 2 began after 5 to 12 seconds and the user says they did not press Next. That did not come back and is not explained, so the app has to keep logging why a song ends
3. A real Timbre screen written in Rust (Dioxus, drawn by the web view): does it look the same, scroll smoothly and take typing, and how much memory and space does it take next to the present app? On a computer: yes, the same pixel for pixel, at 60 frames a second with 10,000 songs (`spike/screens`, removed too). On the phone they load in 0.75 to 1.3 s. Memory there, without the web view's own process: 78 MB before any Rust, 99 MB with the engine ready, 199 MB playing with the screen on, 145 to 160 MB with it off, 270 MB with the screens open. The present app and the Rust one take about the same in the emulator, web view included: 191 and 188 MB on the home page, 193 MB for the Rust app while it plays with the screen off. The present app on the phone: open. How scrolling and typing feel: open
4. The present phone library opens without loss, tried on a copy. Partly. `rust/library` opens a library that today's interface saved with made-up music, and writing it back would lose nothing. It showed that a year is sometimes saved as text, which would have made those songs disappear. The user's own library: open. Today's app 1.0.2 can save a copy of it, and app 0.1 opens that

What a first look at the building blocks found on 28 December 2026, as reported with the spec draft (https://claude.ai/artifact/XTzowZZurU2m7PLXhcQvtY). That was before the phone test:

- The engine works on Android without changes, tried in an emulator up to the audio itself, which the cloud may not fetch. The app switches on `rquickjs`'s `bindgen` option and points `SSL_CERT_DIR` to Android's certificates.
- An app installed beside the present one can't read its files, and its ZIP export holds only audio. For test 4 the present app has to save a copy of its three lists (`library.json`, `files.json`, `downloads.json`). The final app installs over it and reads them where they are. The Last.fm sign-in is stored apart, encrypted with a key that never leaves the phone, so only the final app can read it.
- Sound (`symphonia`, `libopus`, `cpal`) builds for 64-bit phones. In a WebM file it landed up to 5 seconds late when jumping, so the app has to correct that. HE-AAC, gapless M4A and WebM, and M4B chapters are missing.
- The low-delay sound output needs Android 8.0. The user has a Pixel 9a, with Android 17.

## Approvals

- The brief: 28 December 2026, Android first and the computer app later. Changed afterwards (screens in Rust): open
- The design: approved, 28 December 2026. From here the screens stay as they are; a visible change needs the user's yes
- The checked spec: approved, 28 December 2026, with the nine answers in [contradictions.md](contradictions.md)
- Each feature: open
- The release: open

## The screens compared with today's app

Test: 52 photos upright (412 × 915) and 20 sideways, of today's interface and the Rust one with the same made-up music, compared pixel by pixel in Chromium. All the same, except the edges of the letters in one line of the question "Delete Playlist?".

What differs on purpose or is not there yet:

- Pressing Music after looking at Artists goes back to Artists. In today's code that seems to give an empty page.
- Keyboard shortcuts, arrow keys in menus and dragging rows with a mouse are left for the computer app.
- Black bars around YouTube's stills are cut off, and artists get their photo. The user asked for it on 28 December 2026.
