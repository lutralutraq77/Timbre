package app.n_zik.android.timbre

import android.app.Application
import android.os.Looper
import androidx.annotation.OptIn
import androidx.core.net.toUri
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.ParserException
import androidx.media3.common.PlaybackException
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.DataSource
import androidx.media3.datasource.DataSpec
import androidx.media3.datasource.DefaultDataSource
import androidx.media3.datasource.HttpDataSource
import androidx.media3.exoplayer.LoadControl
import androidx.media3.exoplayer.analytics.PlayerId
import androidx.media3.exoplayer.source.MediaSource
import androidx.media3.exoplayer.source.SinglePeriodTimeline
import androidx.media3.exoplayer.upstream.LoadErrorHandlingPolicy
import androidx.test.core.app.ApplicationProvider
import app.n_zik.android.playback.services.refusedByYouTube
import app.n_zik.android.timbre.desktop.DesktopPlayer
import com.metrolist.innertubex.extraction.StreamResolveException
import io.mockk.every
import io.mockk.mockk
import io.mockk.verify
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
    private val refusal = StreamResolveException(StreamResolveException.Reason.UNAVAILABLE, "This track is unavailable.")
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
    fun aNextSongThatKeepsFailingIsNotAskedForAllTheTime() {
        val errors = DesktopPlayer.SongErrors()
        fun wait(failure: IOException, count: Int) = errors.getRetryDelayMsFor(LoadErrorHandlingPolicy.LoadErrorInfo(mockk(), mockk(), failure, count))
        val noAddress = IOException(StreamResolveException(StreamResolveException.Reason.NO_PLAYABLE_STREAM, "No playable stream found for this track."))
        assertEquals("It may be over in a moment", 1000, wait(noAddress, 2))
        assertEquals("It may also go on like this for minutes", 30_000, wait(noAddress, 6))
        assertEquals("YouTube refuses the song", C.TIME_UNSET, wait(IOException(refusal), 1))
        assertEquals("A lost connection may be back at any moment", 5000, wait(IOException("Connection reset"), 6))
        assertEquals("Not a song at all", C.TIME_UNSET, wait(ParserException.createForMalformedContainer("", null), 6))
    }

    @Test
    fun aRefusedSongFailsAtOnce() {
        val source = mockk<DataSource>(relaxed = true)
        every { source.open(any()) } throws IOException(refusal)
        val player = DesktopPlayer.create(ApplicationProvider.getApplicationContext()) { source }
        try {
            player.setMediaItem(MediaItem.fromUri(songs.last()))
            player.prepare()
            for (i in 1..1000) if (player.playerError == null) { shadowOf(Looper.getMainLooper()).idleFor(Duration.ofMillis(10)); Thread.sleep(5) }
            assertTrue(refusedByYouTube(player.playerError!!))
            verify(exactly = 1) { source.open(any()) }
        } finally { player.release() }
    }

    @Test
    fun nextOnTheLockScreenIsLeftToTheInterfaceWhenThePlayerCannotMoveOn() {
        val player = DesktopPlayer.create(ApplicationProvider.getApplicationContext(), DefaultDataSource.Factory(ApplicationProvider.getApplicationContext()))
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
        val refused = PlaybackException("Source error", IOException(refusal), PlaybackException.ERROR_CODE_IO_UNSPECIFIED)
        assertEquals(mapOf("message" to "Source error", "refused" to true, "fetched" to false), told(refused, fetched = false))
        val silence = PlaybackException(null, null, PlaybackException.ERROR_CODE_TIMEOUT)
        assertEquals(mapOf("message" to "Playback failed", "refused" to false, "fetched" to true), told(silence, fetched = true))
    }

    @Test
    fun anAddressThatTheServerRefusesIsRecognised() {
        val address = "https://a.googlevideo.com/videoplayback?id=abcdefghijk&range=0-1000"
        fun answered(code: Int) = PlaybackException("Source error", HttpDataSource.InvalidResponseCodeException(code, null, null, emptyMap(), DataSpec(address.toUri()), byteArrayOf()), PlaybackException.ERROR_CODE_IO_BAD_HTTP_STATUS)
        assertEquals(address, DesktopPlayer.refusedAddress(answered(403)))
        assertEquals(address, DesktopPlayer.refusedAddress(answered(410)))
        assertEquals("The server is only busy", null, DesktopPlayer.refusedAddress(answered(503)))
        assertEquals(null, DesktopPlayer.refusedAddress(PlaybackException("Source error", IOException("Connection reset"), PlaybackException.ERROR_CODE_IO_UNSPECIFIED)))
    }

    private fun told(error: PlaybackException, fetched: Boolean) = DesktopPlayer.failure(error, fetched).let { told -> told.keys().asSequence().associateWith { told.get(it) } }
}
