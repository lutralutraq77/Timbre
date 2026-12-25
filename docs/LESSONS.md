# Lessons for this project

- Every OkHttp client needs `dropDeadConnections()` (`android/extensions/innertube/.../utils/DeadConnections.kt`; the desktop engine sets the same in `engineClient()`). Without it, a request cancelled on a silent HTTP/2 connection leaves that connection in use, and everything fails until a restart. Reproduce with `DeadConnectionsTest` or `npm run check-engine`. (2026-12)
