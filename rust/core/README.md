# Timbre without its screens

What the buttons do, what plays, and everything that is remembered. It knows nothing of Android or web views.

- `src/lib.rs`: `Core::tell(name, json)` answers at once, `Core::ask(name, json)` waits for YouTube Music. Their names are listed there.
- `src/player.rs`, `src/output.rs`: the queue, and the sound. The next song is ready beside the one that plays, and the sound card's own thread changes over, so nothing has to wake up while the screen is off.
- `src/load.rs`, `src/decode.rs`: a song from YouTube or a file, turned into sound.
- `src/downloading.rs`: downloads. `src/store.rs`: the library, saved as today's app saves it. `src/music.rs`: YouTube Music's answers.

Tests: `cargo test` in this folder. `tests/today.cjs` makes `tests/answers/expected.json` with today's code from the same saved answers.

`TIMBRE_STAND_IN=/some/file` plays that file for every song from YouTube, for places where YouTube's sound can't be fetched.
