package app.n_zik.android.timbre

import android.app.Application
import androidx.annotation.OptIn
import androidx.media3.common.util.UnstableApi
import androidx.test.core.app.ApplicationProvider
import app.n_zik.android.playback.services.clearAllFailures
import app.n_zik.android.playback.services.desktopStreamRefused
import app.n_zik.android.playback.services.getFailedClientNames
import app.n_zik.android.playback.services.resolveDesktopStream
import app.n_zik.android.playback.services.streamUrlCache
import app.n_zik.android.timbre.desktop.DesktopService
import app.n_zik.android.timbre.desktop.DesktopStorage
import com.metrolist.innertubex.extraction.StreamResolveException
import io.mockk.coEvery
import io.mockk.every
import io.mockk.mockk
import io.mockk.mockkStatic
import io.mockk.unmockkStatic
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.runBlocking
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.io.File
import java.io.IOException
import java.net.InetAddress
import java.net.ServerSocket
import kotlin.concurrent.thread

@OptIn(UnstableApi::class)
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [33], application = Application::class, manifest = Config.NONE)
class DesktopFetchAheadTest {
    @get:Rule val temporary = TemporaryFolder()
    private val song = JSONObject().put("id", "abcdefghijk").put("kind", "youtube")

    /** Fetches the song, which the player may have [begun] to read, from a server that gives this one [answer]. */
    private fun fetch(answer: String, begun: Boolean = false): DesktopStorage {
        val storage = storage(begun)
        ServerSocket(0, 5, InetAddress.getLoopbackAddress()).use { server ->
            thread(isDaemon = true) { runCatching { server.accept().use { it.getInputStream().read(ByteArray(4096)); it.getOutputStream().write(answer.toByteArray()) } } }
            streamUrlCache.put("abcdefghijk", "http://127.0.0.1:${server.localPort}/audio", emptyMap(), "TEST", 3600)
            val fetched = runBlocking { storage.warm(song) }
            assertEquals(storage.cachedAudio("abcdefghijk") != null, fetched)
        }
        return storage
    }

    private fun storage(begun: Boolean = false): DesktopStorage {
        val host = mockk<DesktopService>(relaxed = true)
        every { host.filesDir } returns temporary.root
        every { host.cacheDir } returns temporary.root
        every { host.scope } returns CoroutineScope(Dispatchers.Default)
        every { host.songs.hasBegun("abcdefghijk") } returns begun
        every { host.getSharedPreferences(any(), any()) } returns ApplicationProvider.getApplicationContext<Application>().getSharedPreferences("desktop", 0)
        return DesktopStorage(host)
    }

    @Before
    fun everyAppMayTry() = clearAllFailures()

    @Test
    fun theInterfaceLearnsThatYouTubeRefusesASong() {
        val storage = storage()
        mockkStatic("app.n_zik.android.playback.services.StreamResolverKt")
        try {
            coEvery { resolveDesktopStream(any()) } throws IOException(StreamResolveException(StreamResolveException.Reason.UNAVAILABLE, "This track is unavailable."))
            assertNull("There is no point in trying again", runBlocking { storage.warm(song) })
            coEvery { resolveDesktopStream(any()) } throws IOException("YouTube did not answer in time")
            assertEquals(false, runBlocking { storage.warm(song) })
        } finally { unmockkStatic("app.n_zik.android.playback.services.StreamResolverKt") }
    }

    @Test
    fun anAddressThatIsRefusedIsNotUsedAgain() {
        assertNull(fetch("HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n").cachedAudio("abcdefghijk"))
        assertNull(streamUrlCache["abcdefghijk"])
        assertEquals("The next address comes from another app", setOf("TEST"), getFailedClientNames("abcdefghijk"))
    }

    @Test
    fun aSongThatThePlayerHasBegunStaysWithTheSameApp() {
        fetch("HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n", begun = true)
        assertNull("A download needs a new address the next time", streamUrlCache["abcdefghijk"])
        assertEquals("Another app can lead to a different file", emptySet<String>(), getFailedClientNames("abcdefghijk"))
    }

    @Test
    fun anAddressThatWasReplacedInTheMeantimeIsLeftAlone() {
        streamUrlCache.put("abcdefghijk", "https://a.googlevideo.com/new", emptyMap(), "TEST", 3600)
        desktopStreamRefused("abcdefghijk", "https://a.googlevideo.com/old")
        assertTrue(streamUrlCache["abcdefghijk"] != null)
        assertEquals(emptySet<String>(), getFailedClientNames("abcdefghijk"))
    }

    @Test
    fun aServerThatIsBusyDoesNotCostTheAddress() {
        assertNull(fetch("HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\n\r\n").cachedAudio("abcdefghijk"))
        assertTrue("The player may be reading from it", streamUrlCache["abcdefghijk"] != null)
        assertEquals(emptySet<String>(), getFailedClientNames("abcdefghijk"))
    }

    @Test
    fun anAddressThatWorksIsKept() {
        val copy = fetch("HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 0-4/5\r\nContent-Length: 5\r\n\r\naudio").cachedAudio("abcdefghijk")
        assertEquals("audio", copy?.readText())
        assertTrue(streamUrlCache["abcdefghijk"] != null)
        assertFalse(File(temporary.root, "desktop-audio").list().orEmpty().any { it.endsWith(".part") })
    }

    @Test
    fun makingRoomForTheCurrentSongLeavesTheNextOneItsCopy() {
        val folder = File(temporary.root, "desktop-audio").apply { mkdirs() }
        val (next, other) = listOf("aaaaaaaaaaa", "bbbbbbbbbbb").mapIndexed { days, id ->
            File(folder, "$id.audio").apply { writeBytes(ByteArray(600_000)); setLastModified(days * 86_400_000L) }
        }
        ApplicationProvider.getApplicationContext<Application>().getSharedPreferences("desktop", 0).edit().putInt("cacheMb", 1).commit()
        assertEquals(true, runBlocking { storage().warm(JSONObject().put("id", "aaaaaaaaaaa").put("kind", "youtube")) })
        fetch("HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 0-4/5\r\nContent-Length: 5\r\n\r\naudio")
        assertFalse("The room is needed", other.isFile)
        assertTrue(next.isFile)
    }
}
