package app.n_zik.android.timbre

import app.n_zik.android.core.network.client.NetworkClientFactory
import app.n_zik.android.timbre.desktop.desktopHttpClient
import it.fast4x.innertube.utils.AUDIO_PING_SECONDS
import okhttp3.OkHttpClient
import okhttp3.Protocol
import okhttp3.Request
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test
import java.io.DataInputStream
import java.io.DataOutputStream
import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger
import kotlin.concurrent.thread

class DeadConnectionsTest {
    @Test fun searchRecoversFromASilentConnection() = recovers(desktopHttpClient(), searches = 2)

    @Test fun playbackRecoversFromASilentConnection() = recovers(NetworkClientFactory.getCachelessClient(), searches = 4)

    @Test fun downloadsRecoverFromASilentConnection() = recovers(desktopHttpClient(AUDIO_PING_SECONDS), searches = 4)

    private fun recovers(client: OkHttpClient, searches: Int) = SilentServer().use { server ->
        val http = client.newBuilder().protocols(listOf(Protocol.H2_PRIOR_KNOWLEDGE)).build()
        // The interface cancels a search after eight seconds.
        fun search(): Boolean {
            val call = http.newCall(Request.Builder().url(server.url).build())
            val limit = thread(isDaemon = true) { runCatching { TimeUnit.SECONDS.sleep(8); call.cancel() } }
            return runCatching { call.execute().use { it.isSuccessful } }.getOrDefault(false).also { limit.interrupt() }
        }
        assertTrue(search()); assertTrue(search())
        assertEquals(1, server.connections.get())
        server.silence()
        assertTrue((1..searches).any { search() }, "$searches requests in a row used the silent connection")
        assertEquals(2, server.connections.get())
    }
}

/** A small HTTP/2 server whose open connections can go silent, as after sleep or a change of network. */
private class SilentServer : AutoCloseable {
    private val socket = ServerSocket(0, 50, InetAddress.getLoopbackAddress())
    private val open = ConcurrentHashMap.newKeySet<Socket>()
    private val silent = ConcurrentHashMap.newKeySet<Socket>()
    val connections = AtomicInteger()
    val url = "http://127.0.0.1:${socket.localPort}/"

    init { thread(isDaemon = true) { runCatching { while (true) socket.accept().let { open += it; connections.incrementAndGet(); thread(isDaemon = true) { runCatching { serve(it) } } } } } }

    /** Open connections stay open but never answer again. New ones work. */
    fun silence() { silent += open }

    private fun serve(connection: Socket) {
        val input = DataInputStream(connection.getInputStream()); val output = DataOutputStream(connection.getOutputStream())
        fun frame(type: Int, flags: Int, stream: Int, body: ByteArray) {
            if (connection in silent) return
            output.writeInt((body.size shl 8) or type); output.writeByte(flags); output.writeInt(stream); output.write(body); output.flush()
        }
        input.readFully(ByteArray(24)) // client preface
        frame(SETTINGS, 0, 0, ByteArray(0))
        while (true) {
            val head = input.readInt(); val flags = input.readUnsignedByte(); val stream = input.readInt()
            val body = ByteArray(head ushr 8).also(input::readFully)
            when (head and 0xff) {
                SETTINGS -> if (flags and ACK == 0) frame(SETTINGS, ACK, 0, ByteArray(0))
                PING -> if (flags and ACK == 0) frame(PING, ACK, 0, body)
                HEADERS -> frame(HEADERS, END_STREAM or END_HEADERS, stream, byteArrayOf(0x88.toByte())) // ":status: 200"
            }
        }
    }

    override fun close() { socket.close(); open.forEach { it.close() } }

    private companion object { const val HEADERS = 1; const val SETTINGS = 4; const val PING = 6; const val ACK = 1; const val END_STREAM = 1; const val END_HEADERS = 4 }
}
