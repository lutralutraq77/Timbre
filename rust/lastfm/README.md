# Timbre's Last.fm

Signs in and tells Last.fm what plays, by the rules of today's Android app: a song longer than 30 seconds counts after half its length or 4 minutes, an audiobook never does.

- `connect`, then `Pending::address` in the browser, then `finish` gives the `Account`. The app keeps it encrypted, under the names that today's app uses.
- `Listening::update` says when there is something to `send`.
- The app gives the internet connection as a `Web`.

As in today's Android app, a play that can't be sent is lost.

Tests: `cargo test`, without internet.
