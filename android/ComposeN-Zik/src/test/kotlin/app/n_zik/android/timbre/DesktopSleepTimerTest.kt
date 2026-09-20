package app.n_zik.android.timbre

import app.n_zik.android.timbre.desktop.DesktopSleepTimer
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test

class DesktopSleepTimerTest {
    @Test
    fun `timer expires after a long gap without renderer ticks`() {
        val timer = DesktopSleepTimer()
        timer.configure(900, false, 100, true)
        assertTrue(timer.advance(900100, true, false))
        assertEquals(0L, timer.remainingMillis)
        assertFalse(timer.advance(901100, true, false))
    }
    @Test
    fun `pause freezes listening countdown and replacement and off cancel previous timer`() {
        val timer = DesktopSleepTimer()
        timer.configure(60, false, 0, true)
        assertFalse(timer.advance(10000, false, false))
        assertEquals(50000L, timer.remainingMillis)
        assertFalse(timer.advance(100000, true, false))
        assertEquals(50000L, timer.remainingMillis)
        timer.configure(30, false, 100000, true)
        assertEquals(30000L, timer.remainingMillis)
        timer.configure(0, false, 100000, true)
        assertFalse(timer.advance(500000, true, true))
    }
    @Test
    fun `end of chapter mode only fires at the media boundary`() {
        val timer = DesktopSleepTimer()
        timer.configure(600, true, 0, true)
        assertFalse(timer.advance(1000000, true, false))
        assertTrue(timer.atEnd)
        assertTrue(timer.advance(1000500, true, true))
        assertFalse(timer.atEnd)
        assertFalse(timer.advance(1001000, false, true))
    }
}
