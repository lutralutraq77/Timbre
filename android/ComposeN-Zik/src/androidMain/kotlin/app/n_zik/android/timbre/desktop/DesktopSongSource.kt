package app.n_zik.android.timbre.desktop

import android.net.Uri
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.DataSource
import androidx.media3.datasource.DataSpec
import java.io.File
import java.util.Deque
import java.util.concurrent.ConcurrentLinkedDeque

/**
 * Plays an online song from the copy fetched ahead of time, if it has arrived by the time the
 * song starts. The queue is handed to the player long before that, so its addresses cannot tell.
 * With the screen off this matters most: the network may be slow or gone when the song changes.
 *
 * ExoPlayer uses one source for a whole song and may open it many times. The first open that works
 * decides, because the copy and the stream can be different formats, and mixing them would break the
 * song. Until then nothing has been read, so a stream that does not open still gives way to a copy.
 */
@UnstableApi
class DesktopSongSource(
    private val upstream: DataSource,
    private val begun: Deque<String>,
    private val playing: () -> String?,
    private val cached: (String) -> File?,
) : DataSource by upstream {
    private var decided = false
    private var copy: Uri? = null

    override fun open(dataSpec: DataSpec): Long {
        val id = dataSpec.uri.takeIf { it.host == "www.youtube.com" }?.getQueryParameter("v")
            ?: return upstream.open(dataSpec)
        if (!decided) { copy = cached(id)?.let(Uri::fromFile); begun.remove(id) }
        return upstream.open(copy?.let(dataSpec::withUri) ?: dataSpec).also { decided = true; if (copy == null) remember(id) }
    }

    private fun remember(id: String) {
        if (id in begun) return
        begun.addLast(id)
        if (begun.size > 2) begun.firstOrNull { it != playing() }?.let(begun::remove)
    }

    // Kotlin's "by" leaves out Java default methods.
    override fun getResponseHeaders(): Map<String, List<String>> = upstream.responseHeaders

    class Factory(
        private val upstream: DataSource.Factory,
        private val playing: () -> String?,
        private val cached: (String) -> File?,
    ) : DataSource.Factory {
        /** The song that plays and the next one, because the player reads no others. The next one can be replaced in the queue. */
        private val begun = ConcurrentLinkedDeque<String>()

        /** Whether the player has read some of the stream of this song. */
        fun hasBegun(id: String) = id in begun
        override fun createDataSource() = DesktopSongSource(upstream.createDataSource(), begun, playing, cached)
    }
}
