package app.n_zik.android.timbre

import android.app.Application
import androidx.test.core.app.ApplicationProvider
import app.n_zik.android.timbre.desktop.DesktopService
import app.n_zik.android.timbre.desktop.DesktopStorage
import io.mockk.every
import io.mockk.mockk
import kotlinx.coroutines.async
import kotlinx.coroutines.test.runTest
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.io.File

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [33], application = Application::class, manifest = Config.NONE)
class DesktopDownloadsTest {
    @get:Rule val temporary = TemporaryFolder()
    private val source = "abcdefghijk"
    private fun track(id: String = "local:download", downloaded: Boolean = true) = JSONObject()
        .put("id", id).put("kind", "local").put("title", "Song")
        .put("sourceId", source).put("downloaded", downloaded)
    private fun fixture(item: JSONObject = track(), outside: Boolean = false): Pair<DesktopStorage, File> {
        val context = ApplicationProvider.getApplicationContext<Application>()
        val host = mockk<DesktopService>(relaxed = true)
        every { host.filesDir } returns temporary.root
        every { host.cacheDir } returns File(temporary.root, "cache").apply { mkdirs() }
        every { host.getSharedPreferences(any(), any()) } answers { context.getSharedPreferences(firstArg(), 0) }
        val directory = File(temporary.root, "desktop").apply { mkdirs() }
        val audio = File(directory, "audio").apply { mkdirs() }
        val file = File(if (outside) temporary.root else audio, "song.m4a").apply { writeText("saved audio") }
        File(directory, "files.json").writeText(JSONObject().put(item.getString("id"), file.path).toString())
        val storage = DesktopStorage(host)
        storage.save(JSONObject().put("library", JSONArray().put(item)).put("favourites", JSONArray().put(item))
            .put("queue", JSONArray().put(item)).put("index", 0)
            .put("playlists", JSONArray().put(JSONObject().put("tracks", JSONArray().put(item)))))
        return storage to file
    }
    @Test fun repeatedAndConcurrentDownloadsReuseLegacyFile() = runTest {
        val (storage, file) = fixture()
        val online = JSONObject().put("id", source).put("kind", "youtube")
        val first = async { storage.download(online) }
        val second = async { storage.download(online) }
        assertEquals("local:download", first.await().getString("id"))
        assertEquals("local:download", second.await().getString("id"))
        assertEquals("saved audio", file.readText())
        assertEquals(1, file.parentFile.listFiles()?.size)
    }
    @Test fun deletingDownloadRemovesFileAndPersistedReferences() = runTest {
        val (storage, file) = fixture()
        assertEquals("local:download", storage.deleteDownload(track()))
        assertFalse(file.exists())
        val saved = storage.load()
        for (key in listOf("library", "favourites", "queue")) assertEquals(0, saved.getJSONArray(key).length())
        assertEquals(-1, saved.getInt("index"))
        assertEquals(0, saved.getJSONArray("playlists").getJSONObject(0).getJSONArray("tracks").length())
        val files = JSONObject(File(temporary.root, "desktop/files.json").readText())
        assertFalse(files.has("local:download"))
    }
    @Test fun forgedDownloadedFlagCannotDeleteImportedAudio() = runTest {
        val (storage, file) = fixture(track(downloaded = false))
        var rejected = false
        try { storage.deleteDownload(track()) } catch (_: IllegalArgumentException) { rejected = true }
        assertTrue(rejected)
        assertTrue(file.exists())
        assertEquals(1, storage.load().getJSONArray("library").length())
    }
    @Test fun downloadMetadataCannotDeleteFileOutsideOwnedAudioDirectory() = runTest {
        val (storage, file) = fixture(outside = true)
        var rejected = false
        try { storage.deleteDownload(track()) } catch (_: IllegalArgumentException) { rejected = true }
        assertTrue(rejected)
        assertTrue(file.exists())
    }
}
