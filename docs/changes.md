# Decisions and their reasons

- 28 December 2026: the rewrite covers the Android app too. The user's choice.
- 28 December 2026: **Android first, the computer app later.** The user's choice. The draft had it the other way round.
- 28 December 2026: **the screens are written again in Rust as well**, now and not later. The user's choice.
- 28 December 2026, Claude's choice, to be tried in the risk test: the screens use Dioxus, which draws through Android's web view. Toolkits that draw everything themselves would lose the user's own CSS, and every screen would have to be designed again.
- 28 December 2026: no stop after the third feature, only a comparison while the work goes on. It follows from the user's "finish the full android rewrite".
- 28 December 2026: the next test app is a real player instead of a tour of the screens. The user found app 0.4 "a bit like a place holder". Importing, exporting and Last.fm follow, and say so when pressed.
- 28 December 2026: today's app gets "Save a Copy of the Library…" in its menu: the lists and settings, without music. The user's yes.
- 28 December 2026, Claude's choice: the test app has the name "Timbre Rust", its own place on the phone and a throwaway key. "Open library copy" and "Share what happened" are in the menu that a long press on its icon opens, so that the screens stay as they are today.
- 28 December 2026: the final app is called just "Timbre", version 1.0.0, tag `android-v1.0.0`. The user's choice. Android goes by the version code, so it has 20 (today's last build has 19).
- 28 December 2026: the lock screen shows YouTube's whole line, such as "Queen • 2.1B views • 14M likes", as today's app does for songs that autoplay or Home chose. In the app and for Last.fm the artist stays apart. The user's wish.
- 28 December 2026, Claude's choice: before it writes to a library for the first time, the app puts a copy into `files/desktop/before-rust`.
- 28 December 2026: the user's real library opened from its copy in app 0.3. Not everything came across, which is fine with the user. They didn't say what was missing.
- 28 December 2026: photos of artists come from a search, which is quicker than their whole page, five at a time. The user found a minute too long.
- 28 December 2026: test-only parts left the app, as the user finds them bloat: the made-up music, the log with "Share what happened", and the settings for an emulator. The first test apps in `spike/` are gone too. The automated tests stay until the user says otherwise; the app never contained them.
- 28 December 2026: an artist is found through one of their songs. Today's app saved songs from autoplay with YouTube's whole line as the artist, so each song made an artist of its own that no search could find, with a song's cover for a photo. The new app puts them together when it opens the library.
- 28 December 2026: the nine questions in `contradictions.md` are decided as recommended. The user's yes. With that, the texts of two player messages changed, and the tests that quote them.
- 28 December 2026, Claude's choice: a live stream that waits as the next song is not fetched before its turn, as it would be out of date. So it starts after a short wait instead of without one.
- 28 December 2026: photos of artists that were saved before are looked up once more, through one of the artist's songs. Version 1.0.0 went by the name and gave MAPHRA the photo of another artist, Maphra, and later versions kept what was saved. Photos found the new way are marked `sure` in the library.
