# Lessons for this project

- Every OkHttp client needs `dropDeadConnections()` (`android/extensions/innertube/.../utils/DeadConnections.kt`; the desktop engine sets the same in `engineClient()`). Without it, a request cancelled on a silent HTTP/2 connection leaves that connection in use, and everything fails until a restart. Reproduce with `DeadConnectionsTest` or `npm run check-engine`. (2026-12)
- Retries stack up. For one song the stream resolver (`StreamResolver.kt`), ExoPlayer and `recover()` in `src/player.js` each try again, so a change in one can keep the lock screen on "buffering" for minutes. Work out the longest wait for one song across all three. The limits are `SILENCE_MILLIS` in `DesktopPlayer.kt` and `PATIENCE` in `src/player.js`. (2026-12)
