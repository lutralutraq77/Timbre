package app.n_zik.android.timbre

import android.app.Application
import android.graphics.Bitmap
import app.n_zik.android.timbre.desktop.DesktopArtwork
import java.io.ByteArrayOutputStream
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [33], application = Application::class, manifest = Config.NONE)
class DesktopArtworkTest {
    @Test
    fun decodesSmallCoversAndDownsamplesLargeCovers() {
        for (size in listOf(128, 2048)) {
            val source = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888)
            val bytes = ByteArrayOutputStream().use { output ->
                assertTrue(source.compress(Bitmap.CompressFormat.PNG, 100, output))
                output.toByteArray()
            }
            val decoded = DesktopArtwork.decode(bytes)
            assertNotNull(decoded)
            assertEquals(minOf(size, 512), decoded?.width)
            assertEquals(minOf(size, 512), decoded?.height)
            decoded?.recycle()
            source.recycle()
        }
    }

    @Test
    fun rejectsInvalidAndOversizedImages() {
        assertNull(DesktopArtwork.decode(byteArrayOf(1, 2, 3)))
        assertNull(DesktopArtwork.decode(ByteArray(4_000_001)))
    }
}
