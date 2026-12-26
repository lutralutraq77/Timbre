package app.n_zik.android.timbre

import android.app.Application
import android.net.Uri
import androidx.annotation.OptIn
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.DataSource
import androidx.media3.datasource.DataSpec
import androidx.media3.datasource.TransferListener
import app.n_zik.android.timbre.desktop.DesktopSongSource
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.io.File
import java.io.IOException

@OptIn(UnstableApi::class)
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [33], application = Application::class, manifest = Config.NONE)
class DesktopSongSourceTest {
    private val opened = mutableListOf<DataSpec>()
    private val upstream = object : DataSource {
        override fun addTransferListener(listener: TransferListener) {}
        override fun open(dataSpec: DataSpec): Long { opened += dataSpec; if (broken) throw IOException("No answer"); return 1 }
        override fun getUri(): Uri? = opened.lastOrNull()?.uri
        override fun close() {}
        override fun read(buffer: ByteArray, offset: Int, length: Int) = -1
    }
    private var cached: File? = null
    private var broken = false
    private var playing: String? = null
    private val factory = DesktopSongSource.Factory({ upstream }, { playing }) { id -> cached.takeIf { id == "abcdefghijk" } }
    private fun song(position: Long = 0, id: String = "abcdefghijk") =
        DataSpec.Builder().setUri("https://www.youtube.com/watch?v=$id").setPosition(position).build()

    @Test
    fun queuedSongUsesTheCopyThatArrivedAfterItWasQueued() {
        val queued = factory.createDataSource()
        cached = File("/cache/abcdefghijk.audio")
        queued.open(song())
        assertEquals("file:///cache/abcdefghijk.audio", opened.single().uri.toString())
    }

    @Test
    fun songNeverChangesBetweenStreamAndCopyWhilePlaying() {
        val streaming = factory.createDataSource()
        streaming.open(song())
        cached = File("/cache/abcdefghijk.audio")
        streaming.open(song(position = 500))
        assertEquals("www.youtube.com", opened.last().uri.host)

        val copy = factory.createDataSource()
        copy.open(song())
        cached = null
        copy.open(song(position = 500))
        assertEquals("file", opened.last().uri.scheme)
        assertEquals(500, opened.last().position)
    }

    @Test
    fun aStreamThatNeverOpenedGivesWayToTheCopy() {
        val song = factory.createDataSource()
        broken = true
        repeat(2) { assertThrows(IOException::class.java) { song.open(song()) } }
        assertEquals("www.youtube.com", opened.last().uri.host)
        cached = File("/cache/abcdefghijk.audio")
        broken = false
        song.open(song())
        assertEquals("file:///cache/abcdefghijk.audio", opened.last().uri.toString())
    }

    @Test
    fun aSongHasBegunOnceItsStreamOpened() {
        broken = true
        assertThrows(IOException::class.java) { factory.createDataSource().open(song()) }
        assertFalse("Nothing was read", factory.hasBegun("abcdefghijk"))
        broken = false
        factory.createDataSource().open(song())
        assertTrue(factory.hasBegun("abcdefghijk"))
        broken = true
        assertThrows(IOException::class.java) { factory.createDataSource().open(song()) }
        assertFalse("It is read from the start the next time", factory.hasBegun("abcdefghijk"))
        broken = false
        cached = File("/cache/abcdefghijk.audio")
        factory.createDataSource().open(song())
        assertFalse("A copy needs no address", factory.hasBegun("abcdefghijk"))
    }

    @Test
    fun onlyTheSongThatPlaysAndTheNextOneCountAsBegun() {
        fun begun() = listOf("aaaaaaaaaaa", "bbbbbbbbbbb", "ccccccccccc", "ddddddddddd").filter(factory::hasBegun)
        val first = factory.createDataSource()
        playing = "aaaaaaaaaaa"
        first.open(song(id = "aaaaaaaaaaa"))
        factory.createDataSource().open(song(id = "bbbbbbbbbbb"))
        first.open(song(id = "aaaaaaaaaaa", position = 500))
        assertEquals(listOf("aaaaaaaaaaa", "bbbbbbbbbbb"), begun())
        playing = "bbbbbbbbbbb"
        factory.createDataSource().open(song(id = "ccccccccccc"))
        assertEquals(listOf("bbbbbbbbbbb", "ccccccccccc"), begun())
        factory.createDataSource().open(song(id = "ddddddddddd"))
        assertEquals("The next song was replaced in the queue", listOf("bbbbbbbbbbb", "ddddddddddd"), begun())
    }

    @Test
    fun otherSongsAndLocalFilesAreLeftAlone() {
        cached = File("/cache/abcdefghijk.audio")
        factory.createDataSource().open(song(id = "zzzzzzzzzzz"))
        assertEquals("www.youtube.com", opened.last().uri.host)
        factory.createDataSource().open(DataSpec(Uri.parse("file:///music/a.mp3")))
        assertEquals("file:///music/a.mp3", opened.last().uri.toString())
    }
}
