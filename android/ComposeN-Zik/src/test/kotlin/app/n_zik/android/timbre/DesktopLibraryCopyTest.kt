package app.n_zik.android.timbre

import android.app.Application
import android.content.Intent
import android.net.Uri
import androidx.test.core.app.ApplicationProvider
import app.n_zik.android.timbre.desktop.DesktopService
import app.n_zik.android.timbre.desktop.DesktopStorage
import io.mockk.coEvery
import io.mockk.every
import io.mockk.mockk
import kotlinx.coroutines.test.runTest
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.io.ByteArrayOutputStream
import java.io.File
import java.util.zip.ZipInputStream

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [33], application = Application::class, manifest = Config.NONE)
class DesktopLibraryCopyTest {
    @get:Rule val temporary = TemporaryFolder()
    private val chosen = Uri.parse("content://documents/copy.zip")
    private val written = ByteArrayOutputStream()

    private fun storage(answer: Intent?): DesktopStorage {
        val context = ApplicationProvider.getApplicationContext<Application>()
        val host = mockk<DesktopService>(relaxed = true)
        every { host.filesDir } returns temporary.root
        every { host.cacheDir } returns File(temporary.root, "cache").apply { mkdirs() }
        every { host.getSharedPreferences(any(), any()) } answers { context.getSharedPreferences(firstArg(), 0) }
        every { host.contentResolver.openOutputStream(chosen, "wt") } returns written
        coEvery { host.pick(any()) } returns answer
        val directory = File(temporary.root, "desktop").apply { mkdirs() }
        File(directory, "audio").mkdirs()
        File(directory, "audio/song.m4a").writeText("audio")
        File(directory, "files.json").writeText(JSONObject().put("local:song", File(directory, "audio/song.m4a").path).toString())
        return DesktopStorage(host)
    }

    @Test fun copyHoldsTheListsAsStoredAndNoAudio() = runTest {
        val storage = storage(Intent().setData(chosen))
        storage.save(JSONObject().put("library", JSONArray().put(JSONObject().put("id", "local:song").put("title", "Søng"))))
        assertEquals(chosen.toString(), storage.copyLibrary())
        val copied = sortedMapOf<String, String>()
        ZipInputStream(written.toByteArray().inputStream()).use { zip ->
            generateSequence { zip.nextEntry }.forEach { copied[it.name] = String(zip.readBytes()) }
        }
        // Nothing was downloaded yet, so there is no list of downloads.
        assertEquals(listOf("files.json", "library.json"), copied.keys.toList())
        for ((name, text) in copied) assertEquals(File(temporary.root, "desktop/$name").readText(), text)
    }

    @Test fun choosingNoPlaceWritesNothing() = runTest {
        val storage = storage(null)
        storage.save(JSONObject().put("library", JSONArray()))
        assertNull(storage.copyLibrary())
        assertEquals(0, written.size())
    }
}
