# Timbre's screens in Rust

Step 2 of `docs/progress.md`: every screen of today's phone app, written in Rust with [Dioxus](https://dioxuslabs.com) and drawn by Android's web view, with Timbre's own style sheet and icons. In the app they show what `rust/core` says, through the object `TimbreCore` that `rust/android` puts on the page. Built with `MADE_UP=1`, they show made-up music in a browser, and nothing plays. The app doesn't contain that part.

- `src/data/`: what the screens show. `core.rs` asks the core, `sample.rs` is the made-up library and the stand-ins for a browser.
- `src/state.rs`: what is open, playing and chosen. `src/find.rs`: the search results, without any screen. The queue is in `rust/library`.
- `src/main.rs` and the other files: the screens, one file for each part of the app.

Build for a browser: `MADE_UP=1 CSS=folder bash rust/ui/build.sh OUT`, then serve `OUT` and open `index.html`. The folder needs `timbre.css`, `icons.css` and `fonts`, which `npm run build-ui` makes from `ui/`. It also needs `wasm-bindgen` in the version that `Cargo.lock` names, and Rust's target `wasm32-unknown-unknown`.

Tests: `cargo test` in this folder.

For trying things: `?songs=10000` after the address gives a large library, and searching for "offline" shows what happens without a connection.
