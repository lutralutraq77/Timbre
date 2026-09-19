package app.n_zik.android.timbre

import it.fast4x.innertube.YtMusic
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.condition.EnabledIfEnvironmentVariable

class TimbreHomeFeedTest {
    @Test
    @EnabledIfEnvironmentVariable(named = "TIMBRE_LIVE_HOME_TEST", matches = "1")
    fun `discovery returns playable home sections without signing in`() = runTest {
        val page = withContext(Dispatchers.IO) {
            withTimeout(50_000) { YtMusic.getHomePage(setLogin = false).getOrThrow() }
        }
        assertTrue(page.sections.any { section -> section.items.any { item -> item?.key != null } },
            "The signed-out home feed must contain actual music recommendations")
    }
}
