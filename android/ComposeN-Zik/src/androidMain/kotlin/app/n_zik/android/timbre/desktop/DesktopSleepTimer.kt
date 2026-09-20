package app.n_zik.android.timbre.desktop

/** Counts listening time on a monotonic clock, independently of WebView timers. */
class DesktopSleepTimer {
    var remainingMillis = 0L
        private set
    var atEnd = false
        private set
    private var previousTime = 0L
    private var wasPlaying = false

    fun configure(seconds: Long, stopAtEnd: Boolean, now: Long, playing: Boolean) {
        remainingMillis = if (stopAtEnd) 0 else seconds.coerceIn(0, 36000) * 1000
        atEnd = stopAtEnd
        previousTime = now
        wasPlaying = playing
    }

    fun advance(now: Long, playing: Boolean, reachedEnd: Boolean): Boolean {
        val active = remainingMillis > 0
        if (active && wasPlaying) remainingMillis = (remainingMillis - (now - previousTime).coerceAtLeast(0)).coerceAtLeast(0)
        previousTime = now
        wasPlaying = playing
        val expired = (active && remainingMillis == 0L) || (atEnd && reachedEnd)
        if (expired) { remainingMillis = 0; atEnd = false }
        return expired
    }
}
