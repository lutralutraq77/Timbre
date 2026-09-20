package app.n_zik.android.timbre

import app.n_zik.android.timbre.desktop.DesktopHttpRequests
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Test

class DesktopHttpRequestsTest {
    @Test fun cancellationStopsOnlyTheRequestedCall() {
        val requests = DesktopHttpRequests()
        val stopped = mutableListOf<String>()
        requests.register("old") { stopped.add("old") }
        requests.register("new") { stopped.add("new") }
        requests.cancel("old")
        assertEquals(listOf("old"), stopped)
        requests.finish("new")
        requests.cancelAll()
        assertEquals(listOf("old"), stopped)
    }
    @Test fun cancellationBeforeWorkerRegistrationStillStopsTheCall() {
        val requests = DesktopHttpRequests()
        var stopped = 0
        requests.cancel("queued")
        requests.register("queued") { stopped++ }
        assertEquals(1, stopped)
    }
    @Test fun shutdownStopsActiveAndQueuedCalls() {
        val requests = DesktopHttpRequests()
        var stopped = 0
        requests.register("active") { stopped++ }
        requests.cancelAll()
        requests.register("queued") { stopped++ }
        assertEquals(2, stopped)
    }
}
