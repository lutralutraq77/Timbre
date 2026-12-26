package app.n_zik.android.timbre.desktop

import androidx.media3.common.Player

/**
 * Notices an online song that does not arrive. Until that is reported, the interface can neither try
 * again nor move on to the next song. ExoPlayer has a check of its own, with one limit for every wait:
 * ten minutes. A short one would also cut off the search for a song's address, which can take a while
 * on a slow connection and would have to start all over again, and files in a cloud folder.
 */
class DesktopSilence {
    private var wait: List<Any?>? = null
    private var since = 0L
    private var addressSince: Long? = null

    /** Whether [player] has received no audio for too long. [hasAddress] tells if YouTube has said where a song is. */
    fun tooLong(now: Long, player: Player, hasAddress: (String) -> Boolean): Boolean {
        val song = player.currentMediaItem?.mediaId?.takeUnless { it.startsWith("local:") }
        val waiting = song != null && player.playbackState == Player.STATE_BUFFERING && player.playWhenReady &&
            player.playbackSuppressionReason == Player.PLAYBACK_SUPPRESSION_REASON_NONE
        val progress = if (waiting) listOf(song, player.currentMediaItemIndex, player.bufferedPosition, player.totalBufferedDuration) else null
        if (progress != wait) { wait = progress; since = now; addressSince = null }
        if (song == null || !waiting) return false
        if (addressSince == null && hasAddress(song)) addressSince = now
        return now >= (addressSince?.plus(AUDIO_MILLIS) ?: (since + ADDRESS_MILLIS))
    }

    companion object {
        const val AUDIO_MILLIS = 30_000L
        const val ADDRESS_MILLIS = 60_000L
    }
}
