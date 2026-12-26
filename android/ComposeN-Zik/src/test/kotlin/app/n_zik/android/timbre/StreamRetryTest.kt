package app.n_zik.android.timbre

import android.app.Application
import androidx.media3.common.PlaybackException
import app.n_zik.android.playback.services.refusedByYouTube
import app.n_zik.android.playback.services.resolveWithRetry
import app.n_zik.android.playback.services.withinTime
import com.metrolist.innertubex.extraction.StreamResolveException
import com.metrolist.innertubex.extraction.StreamResolveException.Reason
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.test.currentTime
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.io.IOException
import java.net.SocketTimeoutException

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [33], application = Application::class, manifest = Config.NONE)
class StreamRetryTest {
    private var tries = 0
    private val resets = mutableListOf<Exception>()

    /** The first try fails with [error], the way the resolver reports it. */
    private fun firstTryFails(error: Exception) = resolveWithRetry(startOver = { resets += it }) { if (++tries == 1) throw error else "address" }

    private fun refusal(reason: Reason) =
        PlaybackException("Stream resolution failed", StreamResolveException(reason, "This track is unavailable."), PlaybackException.ERROR_CODE_IO_UNSPECIFIED)

    @Test
    fun aSilentConnectionGetsASecondTryFromScratch() {
        val silence = PlaybackException("No answer", SocketTimeoutException("timeout"), PlaybackException.ERROR_CODE_IO_UNSPECIFIED)
        assertEquals("address", firstTryFails(silence))
        assertEquals(listOf<Exception>(silence), resets)
    }

    @Test
    fun aSongThatYouTubeRefusesIsNotAskedForAgain() {
        for (reason in listOf(Reason.UNAVAILABLE, Reason.AGE_RESTRICTED)) {
            tries = 0
            val error = assertThrows(PlaybackException::class.java) { firstTryFails(refusal(reason)) }
            assertTrue("The player wraps the error once more", refusedByYouTube(IOException("Unexpected loader error", error)))
            assertEquals(1, tries)
        }
        assertEquals(emptyList<Exception>(), resets)
    }

    @Test
    fun otherFailuresAreNotTakenForARefusal() {
        assertFalse(refusedByYouTube(refusal(Reason.NO_PLAYABLE_STREAM)))
        assertFalse(refusedByYouTube(SocketTimeoutException("timeout")))
    }

    @Test
    fun aLoadThatThePlayerInterruptedIsLeftAtThat() {
        val interrupted = IOException("Stream resolution interrupted", CancellationException("Interrupted", InterruptedException()))
        assertThrows(IOException::class.java) { firstTryFails(interrupted) }
        assertEquals(1, tries)
        assertEquals(emptyList<Exception>(), resets)
    }

    @Test
    fun fetchingAheadStopsWaitingForAnAnswerThatNeverComes() = runTest {
        val error = runCatching { withinTime { awaitCancellation() } }.exceptionOrNull()
        assertTrue("Reported as a lost connection, was $error", error is IOException)
        assertEquals(60_000L, currentTime)
        assertEquals("address", withinTime { "address" })
    }
}
