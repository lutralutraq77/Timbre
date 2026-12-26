package it.fast4x.innertube.utils

import okhttp3.ConnectionPool
import okhttp3.OkHttpClient
import java.util.concurrent.TimeUnit

const val AUDIO_PING_SECONDS = 15L

/**
 * Notices connections that went silent, such as after sleep or a change of network.
 *
 * All HTTP/2 requests to a host share one connection. When a request on a silent connection is
 * cancelled by our own, shorter timeout, OkHttp keeps that connection and gives it to the next
 * request, so every search and song fails until the app is restarted. A ping without an answer
 * closes the connection instead. Audio uses a longer [seconds], because a closed connection interrupts
 * a transfer that a short loss of signal would not. Idle connections close after a minute, which also ends the pings.
 */
fun OkHttpClient.Builder.dropDeadConnections(seconds: Long = 5): OkHttpClient.Builder =
    pingInterval(seconds, TimeUnit.SECONDS).connectionPool(ConnectionPool(5, 1, TimeUnit.MINUTES))
