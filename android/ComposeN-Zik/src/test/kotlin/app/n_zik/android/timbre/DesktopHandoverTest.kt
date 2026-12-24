package app.n_zik.android.timbre

import android.app.Application
import android.os.Looper
import androidx.test.core.app.ApplicationProvider
import app.n_zik.android.timbre.desktop.DesktopHandover
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.shadows.ShadowPowerManager
import java.time.Duration

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [33], application = Application::class, manifest = Config.NONE)
class DesktopHandoverTest {
    private val handover = DesktopHandover(ApplicationProvider.getApplicationContext<Application>())
    private val awake get() = ShadowPowerManager.getLatestWakeLock().isHeld
    private fun pass(millis: Long) = shadowOf(Looper.getMainLooper()).idleFor(Duration.ofMillis(millis))

    @Test
    fun phoneStaysAwakeUntilTheNextSongIsReady() {
        handover.songStopped()
        assertTrue(awake)
        handover.hold(true)
        pass(DesktopHandover.RESPONSE_MILLIS + 1000)
        assertTrue("The hold outlasts the response window", awake)
        handover.songStopped()
        pass(DesktopHandover.RESPONSE_MILLIS + 1000)
        assertTrue("A stopped song does not shorten a hold", awake)
        handover.hold(false)
        assertFalse(awake)
        assertFalse(handover.held)
    }

    @Test
    fun phoneMaySleepWhenNothingFollows() {
        handover.songStopped()
        pass(DesktopHandover.RESPONSE_MILLIS + 1000)
        assertFalse(awake)
        handover.hold(true)
        pass(DesktopHandover.HOLD_MILLIS + 1000)
        assertFalse(awake)
    }
}
