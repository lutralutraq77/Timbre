# Timbre's screens in Rust

Step 2 of `docs/progress.md`: every screen of today's phone app, written in Rust with [Dioxus](https://dioxuslabs.com) and drawn by Android's web view, with Timbre's own style sheet and icons. The music in them is made up. Nothing plays yet.

- `src/data/`: what the screens show. `sample.rs` is the made-up library and the stand-ins for searching, artist pages and downloading. The real app replaces these functions, not the screens.
- `src/state.rs`: what is open, playing and chosen. `src/queue.rs` and `src/find.rs`: the queue and the search results, without any screen.
- `src/main.rs` and the other files: the screens, one file for each part of the app.

Build: `CSS=folder bash rust/ui/build.sh OUT`, then serve `OUT` and open `index.html`. The folder needs `timbre.css`, `icons.css` and `fonts`, which `npm run build-ui` makes from `ui/`. It also needs `wasm-bindgen` in the version that `Cargo.lock` names, and Rust's target `wasm32-unknown-unknown`.

Tests: `cargo test` in this folder.

For trying things: `?songs=10000` after the address gives a large library, and searching for "offline" shows what happens without a connection.
