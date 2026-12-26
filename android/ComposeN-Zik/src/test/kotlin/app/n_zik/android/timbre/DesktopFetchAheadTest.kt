package app.n_zik.android.timbre

import android.app.Application
import androidx.annotation.OptIn
import androidx.media3.common.util.UnstableApi
import androidx.test.core.app.ApplicationProvider
import app.n_zik.android.playback.services.streamUrlCache
import app.n_zik.android.timbre.desktop.DesktopService
import app.n_zik.android.timbre.desktop.DesktopStorage
import io.mockk.every
import io.mockk.mockk
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.runBlocking
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.io.File
import java.net.InetAddress
import java.net.ServerSocket
import kotlin.concurrent.thread

@OptIn(UnstableApi::class)
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [33], application = Application::class, manifest = Config.NONE)
class DesktopFetchAheadTest {
    @get:Rule val temporary = TemporaryFolder()
    private val song = JSONObject().put("id", "abcdefghijk").put("kind", "youtube")

    /** Fetches the song from a server that gives this one [answer]. */
    private fun fetch(answer: String): DesktopStorage {
        val host = mockk<DesktopService>(relaxed = true)
        every { host.filesDir } returns temporary.root
        every { host.cacheDir } returns temporary.root
        every { host.scope } returns CoroutineScope(Dispatchers.Default)
        every { host.getSharedPreferences(any(), any()) } returns ApplicationProvider.getApplicationContext<Application>().getSharedPreferences("desktop", 0)
        val storage = DesktopStorage(host)
        ServerSocket(0, 5, InetAddress.getLoopbackAddress()).use { server ->
            thread(isDaemon = true) { runCatching { server.accept().use { it.getInputStream().read(ByteArray(4096)); it.getOutputStream().write(answer.toByteArray()) } } }
            streamUrlCache.put("abcdefghijk", "http://127.0.0.1:${server.localPort}/audio", emptyMap(), "TEST", 3600)
            val fetched = runBlocking { storage.warm(song) }
            assertEquals(storage.cachedAudio("abcdefghijk") != null, fetched)
        }
        return storage
    }

    @Test
    fun anAddressThatIsRefusedIsNotUsedAgain() {
        assertNull(fetch("HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n").cachedAudio("abcdefghijk"))
        assertNull(streamUrlCache["abcdefghijk"])
    }

    @Test
    fun aServerThatIsBusyDoesNotCostTheAddress() {
        assertNull(fetch("HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\n\r\n").cachedAudio("abcdefghijk"))
        assertTrue("The player may be reading from it", streamUrlCache["abcdefghijk"] != null)
    }

    @Test
    fun anAddressThatWorksIsKept() {
        val copy = fetch("HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 0-4/5\r\nContent-Length: 5\r\n\r\naudio").cachedAudio("abcdefghijk")
        assertEquals("audio", copy?.readText())
        assertTrue(streamUrlCache["abcdefghijk"] != null)
        assertFalse(File(temporary.root, "desktop-audio").list().orEmpty().any { it.endsWith(".part") })
    }
}
