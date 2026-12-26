package app.n_zik.android.timbre.desktop

import android.content.Context
import androidx.media3.common.C
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.common.Timeline
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.DataSource
import androidx.media3.datasource.HttpDataSource
import androidx.media3.exoplayer.DefaultLoadControl
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.LoadControl
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import androidx.media3.exoplayer.upstream.DefaultAllocator
import androidx.media3.exoplayer.upstream.DefaultLoadErrorHandlingPolicy
import androidx.media3.exoplayer.upstream.LoadErrorHandlingPolicy
import app.n_zik.android.playback.services.REFUSED_ADDRESS
import app.n_zik.android.playback.services.answeredByYouTube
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

    private const val RETRY_MILLIS = 30_000L

    fun create(context: Context, songs: DataSource.Factory): ExoPlayer = ExoPlayer.Builder(context)
        .setMediaSourceFactory(DefaultMediaSourceFactory(songs).setLoadErrorHandlingPolicy(SongErrors()))
        .setLoadControl(SongLoadControl())
        .build()

    /**
     * As long as the next song fails to load, ExoPlayer tries again every five seconds until its turn comes.
     * If YouTube has no address for it, each try is several requests, and an app that sends too many is shut
     * out for a while. A lost connection costs YouTube nothing, and may be back at any moment.
     */
    class SongErrors : DefaultLoadErrorHandlingPolicy() {
        override fun getRetryDelayMsFor(failure: LoadErrorHandlingPolicy.LoadErrorInfo): Long {
            val delay = super.getRetryDelayMsFor(failure)
            return when {
                delay == C.TIME_UNSET || refusedByYouTube(failure.exception) -> C.TIME_UNSET
                failure.errorCount > 5 && answeredByYouTube(failure.exception) -> RETRY_MILLIS
                else -> delay
            }
        }
    }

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

    /** The address that the server refused, if that is why a song failed. */
    fun refusedAddress(error: PlaybackException): String? = generateSequence<Throwable>(error) { it.cause }.take(10)
        .filterIsInstance<HttpDataSource.InvalidResponseCodeException>()
        .firstOrNull { it.responseCode in REFUSED_ADDRESS }?.dataSpec?.uri?.toString()

    /** Tells the interface whether another try is worth it. It is when a copy of the song has been [fetched] by now. */
    fun failure(error: PlaybackException, fetched: Boolean): JSONObject = JSONObject()
        .put("message", error.message ?: "Playback failed").put("refused", refusedByYouTube(error)).put("fetched", fetched)
}
