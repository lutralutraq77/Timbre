package app.n_zik.android.timbre

import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test

class TimbreDownloadWorkersTest {
    @Test
    fun `download workers stay bounded and queued downloads all finish`() {
        val executor = TimbreDownloadWorkers.createExecutor()
        val started = CountDownLatch(3)
        val release = CountDownLatch(1)
        val completed = CountDownLatch(6)
        try {
            repeat(6) {
                executor.execute {
                    started.countDown()
                    release.await(5, TimeUnit.SECONDS)
                    completed.countDown()
                }
            }
            assertTrue(started.await(5, TimeUnit.SECONDS))
            assertEquals(3, executor.poolSize)
            assertEquals(3, executor.queue.size)
            assertTrue(executor.allowsCoreThreadTimeOut())
            release.countDown()
            assertTrue(completed.await(5, TimeUnit.SECONDS))
        } finally {
            release.countDown()
            executor.shutdownNow()
        }
    }
}
