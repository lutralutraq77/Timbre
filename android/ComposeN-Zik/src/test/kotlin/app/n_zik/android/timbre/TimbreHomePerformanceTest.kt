package app.n_zik.android.timbre

import it.fast4x.innertube.Innertube
import it.fast4x.innertube.requests.HomePage
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.test.runTest
import org.junit.jupiter.api.Assertions.*
import org.junit.jupiter.api.Test

class TimbreHomePerformanceTest {
    @Test
    fun `successful feed is fetched once rather than three times`() = runTest {
        var calls = 0
        assertEquals("music", loadHomeFeed { calls++; Result.success("music") }.getOrThrow())
        assertEquals(1, calls)
    }

    @Test
    fun `temporary failure retries once and permanent failure is bounded`() = runTest {
        var calls = 0
        val recovered = loadHomeFeed {
            calls++
            if (calls == 1) Result.failure(IllegalStateException("offline")) else Result.success("music")
        }
        assertEquals("music", recovered.getOrThrow())
        assertEquals(2, calls)
        calls = 0
        assertTrue(loadHomeFeed<String> { calls++; Result.failure(IllegalStateException("offline")) }.isFailure)
        assertEquals(2, calls)
    }

    @Test
    fun `cancellation does not trigger another network request`() = runTest {
        var calls = 0
        try {
            loadHomeFeed<String> { calls++; Result.failure(CancellationException("leaving")) }
            fail<Unit>("Cancellation must propagate")
        } catch (_: CancellationException) { }
        assertEquals(1, calls)
    }

    @Test
    fun `lazy shelves exclude dedicated categories and preserve stable distinct keys`() {
        val song = Innertube.SongItem(null, null, null, null, null)
        fun section(title: String) = HomePage.Section(title, null, null, null, listOf(song))
        val first = section("Listen again")
        val second = section("Hidden gems")
        val rows = genericHomeSections(listOf(first, section("Mixed for you"), second, first, section("Empty").copy(items = emptyList())))
        assertEquals(listOf(first, second), rows)
        assertEquals(2, rows.map(::homeSectionKey).toSet().size)
        assertEquals(homeSectionKey(first), homeSectionKey(first.copy(label = "Updated")))
    }
}
