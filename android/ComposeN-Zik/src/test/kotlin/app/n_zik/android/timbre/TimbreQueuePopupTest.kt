package app.n_zik.android.timbre

import app.n_zik.android.R
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertSame
import org.junit.jupiter.api.Test

class TimbreQueuePopupTest {
    @Test
    fun `tap opens popup without starting playback and selection keeps its handler`() {
        val calls = mutableListOf<String>()
        val menu = { calls.add("menu"); Unit }
        val play = { calls.add("play"); Unit }
        songTapAction(false, menu, play)()
        assertEquals(listOf("menu"), calls)
        songTapAction(true, menu, play)()
        songTapAction(false, null, play)()
        assertEquals(listOf("menu", "play", "play"), calls)
    }

    @Test
    fun `download action distinguishes new active and completed downloads`() {
        assertEquals("Download", downloadActionLabel(null))
        assertEquals("Cancel download", downloadActionLabel(androidx.media3.exoplayer.offline.Download.STATE_DOWNLOADING))
        assertEquals("Cancel download", downloadActionLabel(androidx.media3.exoplayer.offline.Download.STATE_QUEUED))
        assertEquals("Remove download", downloadActionLabel(androidx.media3.exoplayer.offline.Download.STATE_COMPLETED))
        assertEquals("Download", downloadActionLabel(androidx.media3.exoplayer.offline.Download.STATE_FAILED))
    }

    private data class Action(val icon: Int, val run: () -> Unit)

    @Test
    fun `queue shortcuts keep original handlers and other actions remain available`() {
        val calls = mutableListOf<String>()
        val next = Action(R.drawable.play_skip_forward) { calls.add("next") }
        val enqueue = Action(R.drawable.enqueue) { calls.add("enqueue") }
        val info = Action(R.drawable.information) { calls.add("info") }
        val playlist = Action(R.drawable.add_in_playlist) { calls.add("playlist") }
        val menu = listOf(info, playlist, enqueue, next)
        val shortcuts = queuePopupActions(menu) { it.icon }
        assertSame(next, shortcuts[0])
        assertSame(enqueue, shortcuts[1])
        shortcuts[0].run()
        assertEquals(listOf("next"), calls)
        shortcuts[1].run()
        assertSame(playlist, shortcuts[2])
        shortcuts[2].run()
        assertEquals(listOf("next", "enqueue", "playlist"), calls)
        assertEquals(listOf(info), menu.filterNot { isQueuePopupAction(it.icon) })
        assertEquals(menu.size, shortcuts.size + menu.count { !isQueuePopupAction(it.icon) })
    }
}
