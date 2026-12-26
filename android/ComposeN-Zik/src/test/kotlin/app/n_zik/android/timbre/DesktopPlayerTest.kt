package app.n_zik.android.timbre

import android.app.Application
import androidx.annotation.OptIn
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.PlaybackException
import androidx.media3.common.util.UnstableApi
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
import org.robolectric.annotation.Config
import java.io.IOException

@OptIn(UnstableApi::class)
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [33], application = Application::class, manifest = Config.NONE)
class DesktopPlayerTest {
    private val songs = listOf("file:///music/a.flac", "content://media/external/audio/media/1", "https://www.youtube.com/watch?v=abcdefghijk")

    /** A song of four minutes, played up to [position] and read [ahead] of that. */
    private fun moment(uri: String, position: Double, ahead: Double, length: Int? = 240, gap: Boolean = true): LoadControl.Parameters {
        val timeline = SinglePeriodTimeline(length?.let { it * C.MICROS_PER_SECOND } ?: C.TIME_UNSET, true, false, false, null, MediaItem.fromUri(uri))
        fun micros(seconds: Double) = (seconds * C.MICROS_PER_SECOND).toLong()
        return LoadControl.Parameters(PlayerId.UNSET, timeline, MediaSource.MediaPeriodId(timeline.getUidOfPeriod(0)),
            micros(position), micros(ahead), 1f, true, gap, C.TIME_UNSET, C.TIME_UNSET)
    }
    private fun loadControl() = DesktopPlayer.SongLoadControl().apply { onPrepared(PlayerId.UNSET) }

    @Test
    fun theEndOfASongDoesNotWaitForTheNextOne() {
        val control = loadControl()
        for (uri in songs) {
            assertTrue("The last second of $uri", control.shouldStartPlayback(moment(uri, position = 239.5, ahead = 0.5)))
            assertFalse("Halfway through $uri", control.shouldStartPlayback(moment(uri, position = 120.0, ahead = 0.5)))
            assertTrue("Enough of $uri", control.shouldStartPlayback(moment(uri, position = 120.0, ahead = 2.0)))
            assertFalse("A stream without an end", control.shouldStartPlayback(moment(uri, position = 239.5, ahead = 0.5, length = null)))
        }
    }

    @Test
    fun aSavedSongIsReadOnWellBeforeItEnds() {
        val control = loadControl()
        for (uri in songs) {
            assertTrue(uri, control.shouldContinueLoading(moment(uri, position = 0.0, ahead = 0.0)))
            assertFalse("$uri is not read all at once", control.shouldContinueLoading(moment(uri, position = 0.0, ahead = 60.0)))
            assertTrue("The song after $uri is found in time", control.shouldContinueLoading(moment(uri, position = 0.0, ahead = 29.0)))
        }
    }

    @Test
    fun nextOnTheLockScreenIsLeftToTheInterfaceWhenThePlayerCannotMoveOn() {
        val player = DesktopPlayer.create(ApplicationProvider.getApplicationContext<Application>(), DefaultMediaSourceFactory(ApplicationProvider.getApplicationContext<Application>()))
        try {
            player.setMediaItems(listOf("a", "b", "c").map { MediaItem.fromUri("file:///music/$it.flac") })
            player.prepare()
            assertFalse("The interface is loading a song", DesktopPlayer.skipToNext(player, held = true))
            assertEquals(0, player.currentMediaItemIndex)
            assertTrue(DesktopPlayer.skipToNext(player, held = false))
            assertEquals(1, player.currentMediaItemIndex)
            player.stop()
            assertFalse("The player has given up on a song", DesktopPlayer.skipToNext(player, held = false))
            assertEquals(1, player.currentMediaItemIndex)
            player.prepare()
            assertTrue(DesktopPlayer.skipToNext(player, held = false))
            assertFalse("Nothing is prepared after the last song", DesktopPlayer.skipToNext(player, held = false))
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
}
