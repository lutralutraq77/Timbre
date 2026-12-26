package app.n_zik.android.timbre

import androidx.media3.common.MediaItem
import androidx.media3.common.Player
import app.n_zik.android.timbre.desktop.DesktopSilence
import io.mockk.every
import io.mockk.mockk
import org.junit.Assert.assertEquals
import org.junit.Test

class DesktopSilenceTest {
    private var state = Player.STATE_BUFFERING
    private var playing = true
    private var song = "abcdefghijk"
    private var received = 0L
    private var address = true
    private val player = mockk<Player>(relaxed = true) {
        every { playbackState } answers { state }
        every { playWhenReady } answers { playing }
        every { playbackSuppressionReason } returns Player.PLAYBACK_SUPPRESSION_REASON_NONE
        every { currentMediaItem } answers { MediaItem.Builder().setMediaId(song).build() }
        every { currentMediaItemIndex } returns 0
        every { bufferedPosition } answers { received }
        every { totalBufferedDuration } returns 0
    }

    /** Looks twice a second, as the service does, and returns the second at which the song counts as silent. */
    private fun silentAfter(events: Map<Int, () -> Unit> = emptyMap()): Double? {
        val silence = DesktopSilence()
        for (tick in 0..400) {
            if (tick % 2 == 0) events[tick / 2]?.invoke()
            if (silence.tooLong(1_000_000L + tick * 500, player) { address }) return tick / 2.0
        }
        return null
    }

    @Test
    fun aSongThatStaysSilentIsReportedAfterHalfAMinute() = assertEquals(30.0, silentAfter())

    @Test
    fun findingTheAddressMayTakeLonger() {
        address = false
        assertEquals(60.0, silentAfter())
        assertEquals("The audio gets its full time after the address", 70.0, silentAfter(mapOf(40 to { address = true })))
    }

    @Test
    fun anAddressThatKeepsFailingDoesNotStartTheCountAgain() =
        assertEquals(30.0, silentAfter(mapOf(10 to { address = false }, 20 to { address = true })))

    @Test
    fun anythingReceivedStartsTheCountAgain() = assertEquals(50.0, silentAfter(mapOf(20 to { received = 1000 })))

    @Test
    fun theNextSongGetsItsOwnTime() = assertEquals(50.0, silentAfter(mapOf(20 to { song = "bbbbbbbbbbb" })))

    @Test
    fun aSongThatPlaysOrIsPausedIsLeftAlone() {
        assertEquals(null, silentAfter(mapOf(20 to { state = Player.STATE_READY })))
        state = Player.STATE_BUFFERING
        assertEquals(null, silentAfter(mapOf(20 to { playing = false })))
    }

    @Test
    fun aFileMayTakeAsLongAsItNeeds() {
        song = "local:song"
        assertEquals("A cloud folder may still be fetching it", null, silentAfter())
    }
}
