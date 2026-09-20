package app.n_zik.android.timbre

import app.n_zik.android.timbre.desktop.DesktopSongStorage
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Test

class DesktopSongStorageTest {
    @Test
    fun `saved songs count each file once and report unknown sizes`() {
        val result = DesktopSongStorage.measure(listOf(
            DesktopSongStorage.Entry("/song.m4a", 1234),
            DesktopSongStorage.Entry("/song.m4a", 1234),
            DesktopSongStorage.Entry("content://audio/2", 2000),
            DesktopSongStorage.Entry("content://audio/3", null)
        ))
        assertEquals(3234L, result.bytes)
        assertEquals(3, result.tracks)
        assertEquals(1, result.unknown)
    }
    @Test
    fun `empty library uses no saved song storage`() {
        assertEquals(DesktopSongStorage.Usage(0, 0, 0), DesktopSongStorage.measure(emptyList()))
    }
}
