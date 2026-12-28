# Decisions and their reasons

- 28 December 2026: the rewrite covers the Android app too. The user's choice.
- 28 December 2026: **Android first, the computer app later.** The user's choice. The draft had it the other way round.
- 28 December 2026: **the screens are written again in Rust as well**, now and not later. The user's choice.
- 28 December 2026, Claude's choice, to be tried in the risk test: the screens use Dioxus, which draws through Android's web view. Toolkits that draw everything themselves would lose the user's own CSS, and every screen would have to be designed again.
- 28 December 2026: no stop after the third feature, only a comparison while the work goes on. It follows from the user's "finish the full android rewrite".
