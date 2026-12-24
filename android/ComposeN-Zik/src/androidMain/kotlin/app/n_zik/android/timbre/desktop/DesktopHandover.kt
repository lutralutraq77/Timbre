package app.n_zik.android.timbre.desktop

import android.content.Context
import android.os.PowerManager

/**
 * Covers the gap between two songs. ExoPlayer keeps the processor awake only while it plays or
 * buffers, so with the screen off a phone could fall asleep before the next song was ready.
 */
class DesktopHandover(context: Context) {
    private val lock = context.getSystemService(PowerManager::class.java)
        .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "Timbre:next-song").apply { setReferenceCounted(false) }

    /** The interface has said that playback is about to continue. */
    var held = false
        private set

    fun hold(value: Boolean) {
        held = value
        if (value) lock.acquire(HOLD_MILLIS) else release()
    }

    /** A song ended or failed: stay awake long enough for the interface to respond. */
    fun songStopped() { if (!held) lock.acquire(RESPONSE_MILLIS) }

    fun release() { if (lock.isHeld) lock.release() }

    companion object {
        const val RESPONSE_MILLIS = 30_000L
        /** How long to wait for a lost connection before a song is given up. */
        const val OFFLINE_MILLIS = 10 * 60_000L
        const val HOLD_MILLIS = OFFLINE_MILLIS + 2 * 60_000L
    }
}
