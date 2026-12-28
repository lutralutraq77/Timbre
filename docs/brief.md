# Brief: Timbre in Rust

Approved by the user on 28 December 2026. Changed the same day: the screens are written again in Rust too, as the user asked. That change is waiting for their yes.

**For:** one person, the user, on their Android phone and later their Linux computer, to play their own music and audiobooks and songs from YouTube Music.

**Why:** one Rust core for both apps. The phone gets the engine that played more songs than Timbre's present one in tests on two computers, and loses the N-Zik code it was built on. The computer app later loses Electron, Java and Python.

**Built in:** Rust, with the playback engine from Music Galaxy. The screens are written again in Rust too, with today's as the design to copy exactly. They are still laid out with CSS and drawn by Android's web view, so the look, themes, your own CSS, typing and screen readers stay the same. On Android a thin layer of Kotlin stays too, for what Android only offers that way, such as playing in the background and the lock screen. Today's Timbre is the reference for how everything looks and works.

## Must have: the Android app

1. It opens your present library: songs, playlists, favourites, queue, settings and audiobook positions. Nothing in it is lost.
2. Local music and audiobooks play, with chapters, saved positions and the sleep timer.
3. Songs and live streams from YouTube Music can be searched and played, and a song that breaks off recovers by itself.
4. Queue, shuffle, repeat and autoplay work as now, and the next song starts without a wait.
5. Music goes on from song to song with the screen off, and the lock screen's buttons work.
6. Songs can be downloaded, and play without internet.
7. The screens look and work as they do now, themes and your own CSS included.
8. Import, export, conversion, Last.fm and choosing the sound output work as now.
9. It takes no more memory or space than the present app.
10. In the end it installs over the present Timbre and keeps its library. Until then, test versions install beside it as a separate app, so the present one stays usable.

## Must have: the Linux app

Started on 28 December 2026, after the Android release, because the user asked for a Linux release and then for "the rust version". They also want it "small fast and functional like the apk". This list waits for their yes.

1. It does everything today's Linux app does, and its screens look the same.
2. It opens today's library with nothing lost, and leaves the old app's own library alone.
3. It takes at most half the memory of today's app, and far less space.
4. Music files stay where the user has them. Whatever changes one of them can't damage it when it is interrupted.
5. Closing the window leaves the music on, and the desktop's media keys work.
6. It is one AppImage that updates itself.

## Not in the first release

New features, a new design, and sync between devices.

## Time budget

No date. After the third feature, local and online songs play on your phone and you can compare it with the present app. The work goes on meanwhile, unless you say stop.

## Stop or rethink if

- Music from the Rust core doesn't keep playing on your phone with the screen off.
- The new app plays fewer songs than the present one on your phone.
- Your library can't be carried over without loss.
