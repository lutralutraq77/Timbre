package app.n_zik.android.timbre.desktop

import android.net.Uri
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.DataSource
import androidx.media3.datasource.DataSpec
import java.io.File

/**
 * Plays an online song from the copy fetched ahead of time, if it has arrived by the time the
 * song starts. The queue is handed to the player long before that, so its addresses cannot tell.
 * With the screen off this matters most: the network may be slow or gone when the song changes.
 *
 * ExoPlayer uses one source for a whole song and may open it many times. The first open decides,
 * because the copy and the stream can be different formats, and mixing them would break the song.
 */
@UnstableApi
class DesktopSongSource(private val upstream: DataSource, private val cached: (String) -> File?) : DataSource by upstream {
    private var decided = false
    private var copy: Uri? = null

    override fun open(dataSpec: DataSpec): Long {
        val id = dataSpec.uri.takeIf { it.host == "www.youtube.com" }?.getQueryParameter("v")
            ?: return upstream.open(dataSpec)
        if (!decided) { copy = cached(id)?.let(Uri::fromFile); decided = true }
        return upstream.open(copy?.let(dataSpec::withUri) ?: dataSpec)
    }

    // Kotlin's "by" leaves out Java default methods.
    override fun getResponseHeaders(): Map<String, List<String>> = upstream.responseHeaders

    class Factory(private val upstream: DataSource.Factory, private val cached: (String) -> File?) : DataSource.Factory {
        override fun createDataSource() = DesktopSongSource(upstream.createDataSource(), cached)
    }
}
