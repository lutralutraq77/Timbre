# Risk test: Timbre's screens in Rust

Throwaway code for step 1 of `docs/progress.md`. Downloads, Playlists and Search are written in Rust with Dioxus 0.7 and shown by a web view, with the present app's own CSS, class names and icons, and made-up songs. The main menu can fill the list with 10,000 songs and switch on `themes/mainlib.css` as your own CSS.

`CSS=FOLDER bash spike/screens/build.sh OUT`, where FOLDER holds `timbre.css`, `icons.css` and `fonts`. Then `SCREENS=OUT` before `../phone/build.sh` puts them in the test app.

What it showed, on 28 December 2026:

- In Chromium at 412 by 915, Downloads and Playlists are the same as in the present app, pixel for pixel. Search lacks only what was left out here: the row with All, Songs, Artists and Albums, the recent searches, and the shelf with albums.
- With 10,000 songs (400 at a time, as now), scrolling stayed at 60 frames a second on a computer without a graphics chip.
- The screens take 382 KB, 0.4 MB of the app.
- They open in the emulator's web view of 2020 (version 83) once the newer WebAssembly features are off. There most icons are missing, because Dioxus gets the names of attributes wrong in that old version. The present app needs help there too. A current phone updates its web view by itself.
- Not tried yet: TalkBack, and typing with a phone's keyboard.
