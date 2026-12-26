package app.n_zik.android.timbre

import android.app.Application
import androidx.media3.common.PlaybackException
import app.n_zik.android.playback.services.clearAllFailures
import app.n_zik.android.playback.services.getFailedClientNames
import app.n_zik.android.playback.services.markClientFailed
import app.n_zik.android.playback.services.refusedByYouTube
import app.n_zik.android.playback.services.resolveWithRetry
import app.n_zik.android.playback.services.withinTime
import app.n_zik.android.playback.services.withoutFailedClients
import com.metrolist.innertubex.extraction.StreamAttemptDiagnostic
import com.metrolist.innertubex.extraction.StreamDiagnostics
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

    /** What the extractor reports. Each of the [outcomes] is one app that it asked as, and the embedded player comes last. */
    private fun refusal(reason: Reason, vararg outcomes: String = arrayOf("playability:UNPLAYABLE"), embedded: Boolean = true): PlaybackException {
        val apps = outcomes.map { StreamAttemptDiagnostic("WEB_REMIX", null, "", it) }
        val asked = StreamDiagnostics(if (embedded) apps + StreamAttemptDiagnostic("WEB_EMBEDDED_PLAYER", null, "", "playability:UNPLAYABLE") else apps, usedAuthenticatedWatchPage = false)
        return PlaybackException("Stream resolution failed", StreamResolveException(reason, "This track is unavailable.", diagnostics = asked), PlaybackException.ERROR_CODE_IO_UNSPECIFIED)
    }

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
    fun aRefusalOnABadConnectionIsNotTheLastWord() {
        // Another app might have been allowed to play the song, but its request got lost, or the token for it.
        for (lost in listOf("request:PlayerRequestTimeoutException", "request:PoTokenException")) {
            tries = 0
            val partly = refusal(Reason.UNAVAILABLE, "playability:UNPLAYABLE", lost)
            assertFalse(refusedByYouTube(partly))
            assertEquals("address", firstTryFails(partly))
        }
        assertFalse("The page of the embedded player got lost", refusedByYouTube(refusal(Reason.AGE_RESTRICTED, embedded = false)))
    }

    @Test
    fun aLoadThatThePlayerInterruptedIsLeftAtThat() {
        val interrupted = IOException("Stream resolution interrupted", CancellationException("Interrupted", InterruptedException()))
        assertThrows(IOException::class.java) { firstTryFails(interrupted) }
        assertEquals(1, tries)
        assertEquals(emptyList<Exception>(), resets)
    }

    @Test
    fun anAppWhoseAddressWasRefusedGetsAnotherChanceIfTheOthersCannotPlayTheSong() = runTest {
        val leftOut = mutableListOf<Set<String>>()
        suspend fun othersAnswer(reason: Reason) = runCatching {
            withoutFailedClients("abcdefghijk") { leftOut += it; if (it.isEmpty()) "address" else throw StreamResolveException(reason, "This track is unavailable.") }
        }
        clearAllFailures()
        markClientFailed("VISIONOS", "abcdefghijk")
        assertTrue("A lost connection says nothing about the others", othersAnswer(Reason.NETWORK).isFailure)
        assertEquals(listOf(setOf("VISIONOS")), leftOut)
        leftOut.clear()
        assertEquals("address", othersAnswer(Reason.UNAVAILABLE).getOrNull())
        assertEquals(listOf(setOf("VISIONOS"), emptySet()), leftOut)
        assertEquals(emptySet<String>(), getFailedClientNames("abcdefghijk"))
    }

    @Test
    fun aSongThatNoAppMayPlayIsAskedForOnce() = runTest {
        clearAllFailures()
        val result = runCatching { withoutFailedClients("abcdefghijk") { tries++; throw refusal(Reason.UNAVAILABLE).cause!! } }
        assertTrue(refusedByYouTube(result.exceptionOrNull()!!))
        assertEquals(1, tries)
    }

    @Test
    fun fetchingAheadStopsWaitingForAnAnswerThatNeverComes() = runTest {
        val error = runCatching { withinTime { awaitCancellation() } }.exceptionOrNull()
        assertTrue("Reported as a lost connection, was $error", error is IOException)
        assertEquals(60_000L, currentTime)
        assertEquals("address", withinTime { "address" })
    }
}
