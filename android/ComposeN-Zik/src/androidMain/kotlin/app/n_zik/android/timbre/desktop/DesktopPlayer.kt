package app.n_zik.android.timbre.desktop

import android.content.Context
import androidx.media3.common.C
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.common.Timeline
import androidx.media3.common.util.UnstableApi
import androidx.media3.exoplayer.DefaultLoadControl
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.LoadControl
import androidx.media3.exoplayer.source.MediaSource
import androidx.media3.exoplayer.upstream.DefaultAllocator
import app.n_zik.android.playback.services.refusedByYouTube
import org.json.JSONObject

/** The native player, set up so that one song cannot keep the next one from playing. */
@UnstableApi
object DesktopPlayer {
    /**
     * ExoPlayer looks at the next song once the current one is read to its end. It reads a streamed song
     * 50 seconds ahead, but lets a saved one run down to a single second, which leaves no time to find and
     * start an online song after it.
     */
    private const val AHEAD_MILLIS = 30_000

    fun create(context: Context, sources: MediaSource.Factory): ExoPlayer =
        ExoPlayer.Builder(context).setMediaSourceFactory(sources).setLoadControl(SongLoadControl()).build()

    class SongLoadControl : DefaultLoadControl(
        DefaultAllocator(true, C.DEFAULT_BUFFER_SEGMENT_SIZE),
        DefaultLoadControl.DEFAULT_MIN_BUFFER_MS, AHEAD_MILLIS,
        DefaultLoadControl.DEFAULT_MAX_BUFFER_MS, 2 * AHEAD_MILLIS,
        DefaultLoadControl.DEFAULT_BUFFER_FOR_PLAYBACK_MS,
        DefaultLoadControl.DEFAULT_BUFFER_FOR_PLAYBACK_FOR_LOCAL_PLAYBACK_MS,
        DefaultLoadControl.DEFAULT_BUFFER_FOR_PLAYBACK_AFTER_REBUFFER_MS,
        DefaultLoadControl.DEFAULT_BUFFER_FOR_PLAYBACK_AFTER_REBUFFER_FOR_LOCAL_PLAYBACK_MS,
        DefaultLoadControl.DEFAULT_TARGET_BUFFER_BYTES,
        DefaultLoadControl.DEFAULT_PRIORITIZE_TIME_OVER_SIZE_THRESHOLDS,
        /* For saved songs too: half a minute of a large file must not fill the memory. */ false,
        DefaultLoadControl.DEFAULT_BACK_BUFFER_DURATION_MS,
        DefaultLoadControl.DEFAULT_RETAIN_BACK_BUFFER_FROM_KEYFRAME,
    ) {
        private val song = Timeline.Period()

        /**
         * After a gap in the sound, ExoPlayer wants another two seconds before it goes on. At the very end
         * of a song those must come from the next one, and when that does not load, the player says
         * "buffering" for ten minutes without reporting an error. So what is left of a song always plays.
         */
        override fun shouldStartPlayback(parameters: LoadControl.Parameters): Boolean {
            val length = parameters.timeline.getPeriodByUid(parameters.mediaPeriodId.periodUid, song).durationUs
            return super.shouldStartPlayback(parameters) ||
                (length != C.TIME_UNSET && parameters.playbackPositionUs + parameters.bufferedDurationUs >= length)
        }
    }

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
