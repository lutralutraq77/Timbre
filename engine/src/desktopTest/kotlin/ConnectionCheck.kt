import io.ktor.client.request.get
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeoutOrNull
import okhttp3.Protocol
import java.io.DataInputStream
import java.io.DataOutputStream
import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicInteger
import kotlin.concurrent.thread

/** Run by the checkConnections task. Fails when songs keep using a connection that went silent. */
object ConnectionCheck {
    @JvmStatic fun main(args: Array<String>) = SilentServer().use { server ->
        engineClient { protocols(listOf(Protocol.H2_PRIOR_KNOWLEDGE)) }.use { client ->
            runBlocking {
                // The extractor gives up on a request after eight seconds.
                suspend fun request() = withTimeoutOrNull(8000) { client.get(server.url).status.value == 200 } ?: false
                check(request() && request() && server.connections.get() == 1) { "Requests do not share a connection" }
                server.silence()
                check(request() || request()) { "The engine kept using a silent connection" }
                check(server.connections.get() == 2) { "Expected one new connection" }
            }
        }
        println("Playback recovers from a silent connection")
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
