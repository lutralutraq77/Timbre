package app.n_zik.android.timbre

import android.app.Application
import android.net.Uri
import android.os.Looper
import androidx.annotation.OptIn
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.DataSource
import androidx.media3.datasource.DataSpec
import androidx.media3.datasource.TransferListener
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.LoadControl
import androidx.media3.exoplayer.analytics.PlayerId
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import androidx.media3.exoplayer.source.MediaSource
import androidx.media3.exoplayer.source.SinglePeriodTimeline
import androidx.test.core.app.ApplicationProvider
import app.n_zik.android.timbre.desktop.DesktopPlayer
import com.metrolist.innertubex.extraction.StreamResolveException
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import java.io.IOException
import java.time.Duration
import java.util.concurrent.CountDownLatch

@OptIn(UnstableApi::class)
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [33], application = Application::class, manifest = Config.NONE)
class DesktopPlayerTest {
    /** A connection that is accepted and then never answers. */
    private class Silent : DataSource {
        override fun addTransferListener(listener: TransferListener) {}
        override fun open(dataSpec: DataSpec): Long = try { CountDownLatch(1).await(); 0 } catch (e: InterruptedException) { throw IOException(e) }
        override fun getUri(): Uri? = null
        override fun close() {}
        override fun read(buffer: ByteArray, offset: Int, length: Int) = -1
    }

    private fun silentPlayer() = DesktopPlayer.create(ApplicationProvider.getApplicationContext<Application>(), DefaultMediaSourceFactory(DataSource.Factory { Silent() })).apply {
        setMediaItems(listOf("abcdefghijk", "bbbbbbbbbbb").map { MediaItem.fromUri("https://www.youtube.com/watch?v=$it") })
        prepare(); play()
    }

    /** Lets the player's own thread keep up with the clock. */
    private fun ExoPlayer.pass(seconds: Int) = repeat(seconds) { shadowOf(playbackLooper).idle(); shadowOf(Looper.getMainLooper()).idleFor(Duration.ofSeconds(1)) }

    @Test
    fun aSongThatNeverArrivesIsReportedWithinHalfAMinute() {
        val player = silentPlayer()
        // The player forgets this error as soon as it has stopped, so only the listener sees it.
        val errors = mutableListOf<Int>()
        player.addListener(object : Player.Listener { override fun onPlayerError(error: PlaybackException) { errors += error.errorCode } })
        try {
            player.pass(25)
            assertEquals("A slow start is not a failure", emptyList<Int>(), errors)
            assertEquals(Player.STATE_BUFFERING, player.playbackState)
            player.pass(10)
            assertEquals(listOf(PlaybackException.ERROR_CODE_TIMEOUT), errors)
        } finally { player.release() }
    }

    @Test
    fun nextOnTheLockScreenIsLeftToTheInterfaceWhenThePlayerCannotMoveOn() {
        val player = silentPlayer()
        try {
            assertFalse("The interface is loading a song", DesktopPlayer.skipToNext(player, held = true))
            assertEquals(0, player.currentMediaItemIndex)
            assertTrue(DesktopPlayer.skipToNext(player, held = false))
            assertEquals(1, player.currentMediaItemIndex)
            assertFalse("Nothing is prepared after the last song", DesktopPlayer.skipToNext(player, held = false))
            player.seekToPreviousMediaItem()
            player.pass(35)
            assertFalse("The player stopped with an error", DesktopPlayer.skipToNext(player, held = false))
            assertEquals(0, player.currentMediaItemIndex)
        } finally { player.release() }
    }

    @Test
    fun theInterfaceLearnsWhetherAnotherTryIsWorthIt() {
        val refusal = PlaybackException("Source error", IOException(StreamResolveException(StreamResolveException.Reason.UNAVAILABLE, "This track is unavailable.")), PlaybackException.ERROR_CODE_IO_UNSPECIFIED)
        assertEquals(mapOf("message" to "Source error", "refused" to true, "fetched" to false), told(refusal, fetched = false))
        val silence = PlaybackException(null, null, PlaybackException.ERROR_CODE_TIMEOUT)
        assertEquals(mapOf("message" to "Playback failed", "refused" to false, "fetched" to true), told(silence, fetched = true))
    }

    private fun told(error: PlaybackException, fetched: Boolean) = DesktopPlayer.failure(error, fetched).let { told -> told.keys().asSequence().associateWith { told.get(it) } }

    @Test
    fun aSavedSongIsReadOnWellBeforeItEnds() {
        val control = DesktopPlayer.loadControl().apply { onPrepared(PlayerId.UNSET) }
        fun reads(uri: String, secondsAhead: Int): Boolean {
            val timeline = SinglePeriodTimeline(240 * C.MICROS_PER_SECOND, true, false, false, null, MediaItem.fromUri(uri))
            return control.shouldContinueLoading(LoadControl.Parameters(PlayerId.UNSET, timeline, MediaSource.MediaPeriodId(timeline.getUidOfPeriod(0)),
                0, secondsAhead * C.MICROS_PER_SECOND, 1f, true, false, C.TIME_UNSET, C.TIME_UNSET))
        }
        for (uri in listOf("file:///music/a.flac", "content://media/external/audio/media/1", "https://www.youtube.com/watch?v=abcdefghijk")) {
            assertTrue(uri, reads(uri, secondsAhead = 0))
            assertFalse("$uri is not read all at once", reads(uri, secondsAhead = 60))
            assertTrue("The song after $uri is found in time", reads(uri, secondsAhead = 29))
        }
    }
}
