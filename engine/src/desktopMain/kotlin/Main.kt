@file:OptIn(kotlin.time.ExperimentalTime::class)

import com.metrolist.innertubex.InnerTube
import com.metrolist.innertubex.cipher.*
import com.metrolist.innertubex.extraction.*
import com.metrolist.innertubex.extraction.strategy.PoTokenProviderKind
import io.ktor.client.HttpClient
import io.ktor.client.engine.okhttp.OkHttp
import io.ktor.client.plugins.HttpTimeout
import io.ktor.client.plugins.contentnegotiation.ContentNegotiation
import io.ktor.serialization.kotlinx.json.json
import kotlinx.coroutines.*
import kotlinx.coroutines.sync.Semaphore
import kotlinx.coroutines.sync.withPermit
import kotlinx.serialization.json.*
import okhttp3.ConnectionPool
import okhttp3.OkHttpClient
import java.util.UUID
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.TimeUnit

private val codec = Json { ignoreUnknownKeys = true; explicitNulls = false; encodeDefaults = true }
private val outputLock = Any()
private fun send(value: JsonObject) = synchronized(outputLock) { println(value.toString()); System.out.flush() }
private fun JsonObject.string(key: String) = this[key]?.jsonPrimitive?.contentOrNull

internal fun engineClient(configure: OkHttpClient.Builder.() -> Unit = {}) = HttpClient(OkHttp) {
    expectSuccess = false
    install(ContentNegotiation) { json(codec) }
    install(HttpTimeout) { requestTimeoutMillis = 60000; connectTimeoutMillis = 30000; socketTimeoutMillis = 60000 }
    engine { config {
        retryOnConnectionFailure(true)
        // A cancelled request leaves a silent HTTP/2 connection in use, so after sleep or a network change
        // every song would fail until a restart. An unanswered ping closes that connection.
        pingInterval(5, TimeUnit.SECONDS); connectionPool(ConnectionPool(5, 1, TimeUnit.MINUTES))
        configure()
    } }
}

// Host interfaces ported from N-Zik's InnerTubeXPlayer. Extraction/cipher/client
// selection comes directly from the unchanged InnerTubeX v0.6.0 source sets.
fun main() = runBlocking {
    val tokens = ConcurrentHashMap<String, CompletableDeferred<JsonObject?>>()
    val tokenProvider = object : TokenProvider {
        override val capabilities = TokenProviderCapabilities(setOf(PoTokenProviderKind.WEB_BOTGUARD), usesWebView = true)
        override suspend fun getPoToken(videoId: String, visitorData: String, cookie: String?): PoTokenResult? {
            val id = UUID.randomUUID().toString()
            val result = CompletableDeferred<JsonObject?>()
            tokens[id] = result
            try {
                send(buildJsonObject { put("type", "token"); put("id", id); put("videoId", videoId); put("visitorData", visitorData) })
                val value = withTimeoutOrNull(8000) { result.await() } ?: return null
                return PoTokenResult(value.string("playerRequestToken") ?: return null,
                    value.string("streamingDataToken") ?: return null, visitorData)
            } finally { tokens.remove(id) }
        }
        override suspend fun invalidateAttestation() { send(buildJsonObject { put("type", "invalidateTokens") }) }
    }
    val client = engineClient()
    val innerTube = InnerTube(client)
    val repository = object : PlayerConfigRepository {
        override val enabled = true
        override val sourceUrl = "https://raw.githubusercontent.com/ZemerTeam/zemer-cipher/master/library/src/main/assets/player_configs.json"
        override val defaultSourceUrl = sourceUrl
        override var cachedJson = ""
        override var cachedAtMs = 0L
        override var cachedSourceUrl = ""
        override var cachedEtag = ""
    }
    val store = RemotePlayerConfigStore(client, repository)
    val cipher = YouTubeCipherService(client, store)
    val delegate = YtConfigParserImpl(client, innerTube, store)
    val config = object : YtConfigParser by delegate {
        override suspend fun fetchConfig(videoId: String, useLoginCookies: Boolean): PlayerConfig =
            try { delegate.fetchConfig(videoId, useLoginCookies) }
            catch (error: IllegalStateException) { delegate.fetchEmbeddedConfig(videoId, useLoginCookies = false) }
    }
    val extractor = InnerTubeExtractor(configParser = config, cipherService = cipher, innerTube = innerTube, tokenProvider = tokenProvider)
    val jobs = ConcurrentHashMap<String, Job>()
    val permits = Semaphore(3)
    send(buildJsonObject { put("type", "ready"); put("engine", "InnerTubeX"); put("version", "v0.6.0") })
    try {
        while (true) {
            val line = readlnOrNull() ?: break
            if (line.length > 1024 * 1024) break
            val request = runCatching { codec.parseToJsonElement(line).jsonObject }.getOrNull() ?: continue
            val id = request.string("id") ?: continue
            when (request.string("type")) {
                "tokenResult" -> tokens.remove(id)?.complete(request["value"] as? JsonObject)
                "cancel" -> jobs.remove(id)?.cancel()
                "prepare" -> {
                    jobs[id] = launch(Dispatchers.Default) {
                        try {
                            withTimeout(30000) { extractor.prewarm() }
                            send(buildJsonObject { put("type", "result"); put("id", id); put("value", true) })
                        } catch (error: Exception) {
                            send(buildJsonObject { put("type", "result"); put("id", id); put("error", "Background music preparation did not finish.") })
                        } finally { jobs.remove(id) }
                    }
                }
                "extract" -> {
                    val videoId = request.string("videoId") ?: continue
                    if (!Regex("^[a-zA-Z0-9_-]{11}$").matches(videoId) || jobs.size >= 6) {
                        send(buildJsonObject { put("type", "result"); put("id", id); put("error", "Invalid or excessive playback request.") }); continue
                    }
                    jobs[id] = launch(Dispatchers.Default) {
                        try {
                            var configRefreshed = false
                            val stream = withTimeout(120000) {
                                permits.withPermit {
                                    if (request["refresh"]?.jsonPrimitive?.booleanOrNull == true) configRefreshed = cipher.refreshAfterStreamRejection()
                                    extractor.extract(videoId,
                                        ContentHints().withStreamCapabilities(allowHls = false, allowSabr = false, allowBoundedRange = true),
                                        excludedClients = if (configRefreshed) emptySet() else request["excludedClients"]?.jsonArray?.map { it.jsonPrimitive.content }?.toSet() ?: emptySet(),
                                        audioQuality = AudioQuality.AUTO,
                                        clientPlaybackNonce = generateClientPlaybackNonce())
                                }
                            } ?: error("No playable stream")
                            check(stream.sabrBootstrap == null)
                            val value = buildJsonObject {
                                put("url", stream.audioUrl); put("headers", JsonObject(stream.headers.mapValues { JsonPrimitive(it.value) }))
                                put("expires", stream.expiresAt?.toEpochMilliseconds() ?: (System.currentTimeMillis() + 300000))
                                put("contentLength", stream.contentLengthBytes?.let(::JsonPrimitive) ?: JsonNull)
                                put("mimeType", stream.mimeType ?: "audio/mp4"); put("client", stream.clientName); put("profile", stream.profileId)
                                put("requireBoundedRange", stream.requireBoundedRange); put("useRangeChunks", stream.useRangeChunks)
                                put("rangeChunkSizeBytes", stream.rangeChunkSizeBytes)
                                put("engine", "InnerTubeX v0.6.0"); put("configRefreshed", configRefreshed)
                            }
                            send(buildJsonObject { put("type", "result"); put("id", id); put("value", value) })
                        } catch (error: Exception) {
                            val reason = (error as? StreamResolveException)?.reason?.name ?: if (error is TimeoutCancellationException) "TIMEOUT" else "UNAVAILABLE"
                            send(buildJsonObject { put("type", "result"); put("id", id); put("error", "Playback engine could not resolve this song ($reason).") })
                        } finally { jobs.remove(id) }
                    }
                }
            }
        }
    } finally {
        jobs.values.forEach { it.cancel() }
        tokens.values.forEach { it.cancel() }
        coroutineContext.cancelChildren()
        cipher.dispose(); innerTube.close(); client.close()
    }
}
