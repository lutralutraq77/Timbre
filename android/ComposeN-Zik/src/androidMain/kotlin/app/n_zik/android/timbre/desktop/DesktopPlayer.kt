package app.n_zik.android.timbre.desktop

import android.content.Context
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
import androidx.media3.exoplayer.DefaultLoadControl
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.source.MediaSource
import app.n_zik.android.playback.services.refusedByYouTube
import org.json.JSONObject

/** The native player, set up to notice a song that stops arriving and to start early on the next one. */
@UnstableApi
object DesktopPlayer {
    /**
     * How long a song may wait without receiving any audio. ExoPlayer's own limit is ten minutes, and
     * until it reports a problem the interface can neither try again nor move on to the next song.
     */
    const val SILENCE_MILLIS = 30_000

    /**
     * ExoPlayer looks at the next song once the current one is read to its end. It reads a streamed song
     * 50 seconds ahead, but lets a saved one run down to a single second, which leaves no time to find and
     * start an online song after it.
     */
    const val AHEAD_MILLIS = 30_000

    fun create(context: Context, sources: MediaSource.Factory): ExoPlayer = ExoPlayer.Builder(context)
        .setMediaSourceFactory(sources)
        .setLoadControl(loadControl())
        .setStuckBufferingDetectionTimeoutMs(SILENCE_MILLIS)
        .build()

    fun loadControl(): DefaultLoadControl = DefaultLoadControl.Builder()
        .setBufferDurationsMsForLocalPlayback(
            AHEAD_MILLIS,
            2 * AHEAD_MILLIS,
            DefaultLoadControl.DEFAULT_BUFFER_FOR_PLAYBACK_FOR_LOCAL_PLAYBACK_MS,
            DefaultLoadControl.DEFAULT_BUFFER_FOR_PLAYBACK_AFTER_REBUFFER_FOR_LOCAL_PLAYBACK_MS,
        )
        // Half a minute of a large file must not fill the memory.
        .setPrioritizeTimeOverSizeThresholdsForLocalPlayback(false)
        .build()

    /**
     * Moves on to a prepared song without the interface. A player that stopped with an error stays silent
     * if it only changes songs, and during a hold the interface is already loading one, so then it must do it.
     */
    fun skipToNext(player: Player, held: Boolean): Boolean {
        if (held || player.playbackState == Player.STATE_IDLE || !player.hasNextMediaItem()) return false
        player.seekToNextMediaItem()
        return true
    }

    /** Tells the interface whether another try is worth it. It is when a copy of the song has been [fetched] by now. */
    fun failure(error: PlaybackException, fetched: Boolean): JSONObject = JSONObject()
        .put("message", error.message ?: "Playback failed").put("refused", refusedByYouTube(error)).put("fetched", fetched)
}
