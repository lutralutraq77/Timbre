package app.n_zik.android.timbre.desktop

import it.fast4x.innertube.utils.dropDeadConnections
import okhttp3.OkHttpClient
import java.util.concurrent.TimeUnit

/** Used for search and Last.fm, and with a longer [pingSeconds] for downloads. */
internal fun desktopHttpClient(pingSeconds: Long = 5): OkHttpClient = OkHttpClient.Builder().dropDeadConnections(pingSeconds)
    .connectTimeout(15, TimeUnit.SECONDS).readTimeout(30, TimeUnit.SECONDS).callTimeout(60, TimeUnit.SECONDS).build()

/** Only bridge HTTP requests are cancelled; playback and downloads use separate calls. */
internal class DesktopHttpRequests {
    private val active = mutableMapOf<String, () -> Unit>()
    private val cancelled = linkedSetOf<String>()
    private var closed = false

    @Synchronized fun register(token: String, cancel: () -> Unit) {
        if (closed || cancelled.remove(token)) cancel() else active[token] = cancel
    }

    @Synchronized fun cancel(token: String) {
        require(token.length in 1..100)
        val action = active.remove(token)
        if (action != null) action() else {
            // Cancellation can arrive before an IO worker registers its request.
            cancelled.add(token)
            if (cancelled.size > 256) cancelled.remove(cancelled.first())
        }
    }

    @Synchronized fun finish(token: String) {
        active.remove(token)
        cancelled.remove(token)
    }

    @Synchronized fun cancelAll() {
        closed = true
        active.values.forEach { it() }
        active.clear()
        cancelled.clear()
    }
}
