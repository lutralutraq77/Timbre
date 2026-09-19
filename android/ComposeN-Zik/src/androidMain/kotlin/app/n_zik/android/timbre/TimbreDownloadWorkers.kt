package app.n_zik.android.timbre

import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.ThreadPoolExecutor
import java.util.concurrent.TimeUnit

/** Bound blocking audio transfers; preparation runs separately to avoid starvation. */
internal object TimbreDownloadWorkers {
    const val PARALLEL_DOWNLOADS = 3

    fun createExecutor(): ThreadPoolExecutor = ThreadPoolExecutor(
        PARALLEL_DOWNLOADS,
        PARALLEL_DOWNLOADS,
        30L,
        TimeUnit.SECONDS,
        LinkedBlockingQueue<Runnable>()
    ).apply { allowCoreThreadTimeOut(true) }
}
