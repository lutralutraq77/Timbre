package app.n_zik.android.timbre.desktop

import android.app.*
import android.content.*
import android.net.Uri
import android.os.*
import android.webkit.*
import androidx.core.app.NotificationCompat
import androidx.media3.common.*
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.DefaultDataSource
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import androidx.webkit.WebViewAssetLoader
import app.n_zik.android.R
import app.n_zik.android.download.utils.MyDownloadHelper
import app.n_zik.android.playback.services.createDataSourceFactory
import app.n_zik.android.playback.services.streamUrlCache
import kotlinx.coroutines.*
import org.json.JSONArray
import org.json.JSONObject
import timber.log.Timber
import java.util.concurrent.ConcurrentHashMap

@UnstableApi
class DesktopService : Service() {
    inner class LocalBinder : Binder() { val service get() = this@DesktopService }
    var activity: DesktopActivity? = null
    lateinit var web: WebView
    private lateinit var player: ExoPlayer
    lateinit var storage: DesktopStorage
    val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private val tracks = ConcurrentHashMap<String, JSONObject>()
    private lateinit var mediaSession: android.media.session.MediaSession
    private var playbackError: String? = null
    private var sourceVersion = 0
    private var loaded = false
    private var current: JSONObject? = null
    private var started = false
    private var backgroundOperations = 0
    private val jobs = ConcurrentHashMap<String, Job>()
    private val stateLock = kotlinx.coroutines.sync.Mutex()
    override fun onBind(intent: Intent?) = LocalBinder()
    override fun onCreate() {
        super.onCreate()
        storage = DesktopStorage(this)
        val loader = WebViewAssetLoader.Builder().addPathHandler("/assets/", WebViewAssetLoader.AssetsPathHandler(this)).build()
        WebView.setWebContentsDebuggingEnabled(app.n_zik.android.BuildConfig.DEBUG)
        web = WebView(this)
        web.settings.javaScriptEnabled = true
        web.settings.domStorageEnabled = true
        web.settings.allowFileAccess = false
        web.settings.allowContentAccess = false
        web.settings.mediaPlaybackRequiresUserGesture = false
        web.settings.setSupportMultipleWindows(false)
        web.webViewClient = object : WebViewClient() {
            override fun shouldInterceptRequest(view: WebView?, request: WebResourceRequest): WebResourceResponse? = loader.shouldInterceptRequest(request.url)
            override fun shouldOverrideUrlLoading(view: WebView?, request: WebResourceRequest): Boolean = true
        }
        web.addJavascriptInterface(Bridge(), "TimbreAndroid")
        player = ExoPlayer.Builder(this)
            .setMediaSourceFactory(DefaultMediaSourceFactory(DefaultDataSource.Factory(this, MyDownloadHelper.createDataSourceFactory())))
            .build()
        player.setAudioAttributes(AudioAttributes.Builder().setUsage(C.USAGE_MEDIA).setContentType(C.AUDIO_CONTENT_TYPE_MUSIC).build(), true)
        mediaSession = android.media.session.MediaSession(this, "Timbre")
        mediaSession.setCallback(object : android.media.session.MediaSession.Callback() {
            override fun onPlay() { if(!player.playWhenReady)event("transport","toggle") }
            override fun onPause() { player.pause() }
            override fun onSkipToNext() { event("transport","next") }
            override fun onSkipToPrevious() { event("transport","previous") }
            override fun onSeekTo(position: Long) { player.seekTo(position) }
        })
        mediaSession.isActive = true
        player.setHandleAudioBecomingNoisy(true)
        player.setWakeMode(C.WAKE_MODE_LOCAL)
        player.addListener(object : Player.Listener {
            override fun onPlaybackStateChanged(state: Int) {
                when (state) {
                    Player.STATE_READY -> { if (!loaded) { loaded = true; audio("loadedmetadata") }; audio("playing") }
                    Player.STATE_BUFFERING -> audio("waiting")
                    Player.STATE_ENDED -> audio("ended")
                }
            }
            override fun onPlayWhenReadyChanged(value: Boolean, reason: Int) { audio(if(value) "play" else "pause"); notification() }
            override fun onPlayerError(error: PlaybackException) { audio("error", error.message ?: "Playback failed") }
        })
        scope.launch {
            withContext(Dispatchers.IO) { MyDownloadHelper.getDownloadManager(this@DesktopService) }
            web.loadUrl("https://appassets.androidplatform.net/assets/timbre/index.html")
            while (isActive) { delay(500); audio("timeupdate") }
        }
    }
    inner class Bridge {
        @JavascriptInterface fun request(raw: String) {
            if(raw.length > 8_000_000) return
            scope.launch {
                val request = runCatching { JSONObject(raw) }.getOrNull() ?: return@launch
                val id = request.optInt("id")
                val method = request.optString("method")
                try {
                    val value = invoke(method, request.optJSONArray("args") ?: JSONArray())
                    reply(id, JSONObject().put("ok",true).put("value",value ?: JSONObject.NULL))
                } catch (error: Exception) {
                    Timber.tag("TimbreDesktop").w("Operation failed: %s (%s)", method, error.javaClass.simpleName)
                    reply(id, JSONObject().put("ok",false).put("error",error.message ?: "Operation failed"))
                }
            }
        }
    }
    private fun reply(id: Int, value: JSONObject) { web.evaluateJavascript("window.timbreNativeReply($id,$value)",null) }
    fun event(name: String, value: Any) { scope.launch { web.evaluateJavascript("window.timbreNativeEvent?.(${JSONObject.quote(name)},${JSONArray().put(value).toString().let { it.substring(1,it.length-1) }})",null) } }
    private fun audio(type: String, error: String? = null) {
        if(error!=null)playbackError=error
        val duration = if(player.duration>0) player.duration/1000.0 else 0.0
        mediaSession.setPlaybackState(android.media.session.PlaybackState.Builder()
            .setActions(android.media.session.PlaybackState.ACTION_PLAY or android.media.session.PlaybackState.ACTION_PAUSE or android.media.session.PlaybackState.ACTION_SKIP_TO_NEXT or android.media.session.PlaybackState.ACTION_SKIP_TO_PREVIOUS or android.media.session.PlaybackState.ACTION_SEEK_TO)
            .setState(if(player.isPlaying)android.media.session.PlaybackState.STATE_PLAYING else android.media.session.PlaybackState.STATE_PAUSED,player.currentPosition,1f).build())
        event("audio",JSONObject().put("type",type).put("state",JSONObject().put("paused",!player.playWhenReady).put("currentTime",player.currentPosition/1000.0).put("duration",duration).put("error",playbackError?.let { JSONObject().put("message",it) } ?: JSONObject.NULL)))
    }
    private suspend fun invoke(method: String, args: JSONArray): Any? { return when(method) {
        "load" -> withContext(Dispatchers.IO) { storage.load() }
        "save" -> { stateLock.lock();try { withContext(Dispatchers.IO) { storage.save(args.getJSONObject(0)) } }finally { stateLock.unlock() }; null }
        "video-info" -> withContext(Dispatchers.IO) { storage.videoInfo(args.getString(0)) }
        "http" -> withContext(Dispatchers.IO) { storage.http(args.getString(0),args.getJSONObject(1)) }
        "stream" -> { val track=args.getJSONObject(0); val id=track.getString("id");require(id.startsWith("local:")||id.matches(Regex("[\\w-]{11}")));tracks[id]=track;if(args.optBoolean(1))streamUrlCache.invalidate(id);"timbre:$id" }
        "audio-source" -> { val version=++sourceVersion;val id=args.getString(0).removePrefix("timbre:"); val track=requireNotNull(tracks[id]); current=track; loaded=false;playbackError=null
            mediaSession.setMetadata(android.media.MediaMetadata.Builder().putString(android.media.MediaMetadata.METADATA_KEY_TITLE,track.optString("title")).putString(android.media.MediaMetadata.METADATA_KEY_ARTIST,track.optString("artist")).putLong(android.media.MediaMetadata.METADATA_KEY_DURATION,(track.optDouble("duration",0.0)*1000).toLong()).build())
            val uri=withContext(Dispatchers.IO) { storage.playbackUri(track) }
            if(version!=sourceVersion)return null
            player.setMediaItem(MediaItem.Builder().setMediaId(id).setCustomCacheKey(id).setUri(uri).setMediaMetadata(MediaMetadata.Builder().setTitle(track.optString("title")).setArtist(track.optString("artist")).build()).build());player.prepare();null }
        "audio-play" -> { player.play();foreground();null }
        "audio-pause" -> { player.pause();null }
        "audio-clear" -> { sourceVersion++;loaded=false;playbackError=null;player.stop();player.clearMediaItems();null }
        "audio-seek" -> { player.seekTo((args.getDouble(0).coerceAtLeast(0.0)*1000).toLong());null }
        "audio-devices" -> {
            val devices=getSystemService(android.media.AudioManager::class.java).getDevices(android.media.AudioManager.GET_DEVICES_OUTPUTS)
            JSONArray().also { list -> devices.forEach { list.put(JSONObject().put("deviceId",it.id.toString()).put("label",it.productName.toString()).put("kind","audiooutput")) } }
        }
        "audio-output" -> {
            val id=args.optString(0);val devices=getSystemService(android.media.AudioManager::class.java).getDevices(android.media.AudioManager.GET_DEVICES_OUTPUTS)
            val selected=if(id.isBlank())null else requireNotNull(devices.firstOrNull { it.id.toString()==id }) { "Audio output is unavailable" }
            player.setPreferredAudioDevice(selected);null
        }
        "audio-volume" -> { player.volume=args.getDouble(0).toFloat().coerceIn(0f,1f);null }
        "import" -> backgroundTask { storage.importFiles(args.optBoolean(0),args.optBoolean(1)) }
        "file-details" -> withContext(Dispatchers.IO) { storage.details(args.getJSONObject(0)) }
        "local-tree" -> withContext(Dispatchers.IO) { storage.tree() }
        "reveal-file" -> { storage.share(args.getJSONObject(0));null }
        "download" -> download(args.getJSONObject(0))
        "cancel-download" -> { jobs[args.getString(0)]?.cancel();null }
        "save-audio" -> backgroundTask { storage.exportOne(args.getJSONObject(0),args.getString(1)) }
        "export-library" -> backgroundTask { storage.exportZip(args.getJSONArray(0),args.getString(1)) }
        "cancel-export" -> { storage.cancelExport();null }
        "cache-status" -> withContext(Dispatchers.IO) { storage.cacheStatus() }
        "cache-limit" -> withContext(Dispatchers.IO) { storage.cacheLimit(args.getInt(0)) }
        "cache-clear" -> withContext(Dispatchers.IO) { storage.clearCache() }
        "cache-track", "warm" -> { val track=args.getJSONObject(0); if(track.optString("kind")=="youtube")storage.warm(track);true }
        "connections-state" -> storage.connections.state()
        "lastfm-connect" -> storage.connections.connect(args.getString(0),args.getString(1))
        "lastfm-finish" -> storage.connections.finish()
        "lastfm-disconnect" -> storage.connections.disconnect()
        "discord-connect" -> throw IllegalStateException("Discord desktop IPC is unavailable on Android. Use Discord on your computer for this connection.")
        "discord-disconnect" -> storage.connections.state()
        "presence" -> { storage.connections.presence(args.getJSONObject(0));null }
        "update-status" -> JSONObject().put("status","idle").put("message","Timbre Android · desktop interface")
        "check-updates" -> { openUrl("https://github.com/lutralutraq77/Timbre/releases");JSONObject().put("status","idle").put("message","Opened Timbre releases. Install the newest APK to update.") }
        "quit" -> { player.pause();activity?.finish();stopSelf();null }
        else -> throw IllegalArgumentException("Unknown Android operation: $method")
    }
    }
    private suspend fun download(track: JSONObject): JSONObject? {
        val id=track.getString("id");require(!jobs.containsKey(id)&&jobs.size<2) { "Wait for the current downloads to finish." }
        val job=currentCoroutineContext()[Job] ?: error("Missing download job")
        jobs[id]=job
        try { return backgroundTask { storage.download(track) } } finally { jobs.remove(id) }
    }
    fun openUrl(url: String) { require(url.startsWith("https://")); startActivity(Intent(Intent.ACTION_VIEW,Uri.parse(url)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
    suspend fun pick(intent: Intent): Intent? = requireNotNull(activity) { "Open Timbre to choose a file." }.pick(intent)
    private suspend fun <T> backgroundTask(block: suspend () -> T): T {
        backgroundOperations++
        try { foreground();return block() }
        finally { backgroundOperations--;foreground() }
    }
    private fun foreground() {
        val media=player.playWhenReady
        val data=backgroundOperations>0
        if(!media&&!data) { if(started)stopForeground(STOP_FOREGROUND_DETACH);started=false;return }
        if(Build.VERSION.SDK_INT>=26)getSystemService(NotificationManager::class.java).createNotificationChannel(NotificationChannel("desktop-playback","Timbre playback",NotificationManager.IMPORTANCE_LOW))
        started=true
        if(Build.VERSION.SDK_INT>=29) {
            val types=(if(media)android.content.pm.ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK else 0) or (if(data)android.content.pm.ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC else 0)
            startForeground(410,buildNotification(),types)
        }else startForeground(410,buildNotification())
    }
    private fun buildNotification(): Notification {
        val flags=PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        val open=PendingIntent.getActivity(this,0,Intent(this,DesktopActivity::class.java),flags)
        val builder=NotificationCompat.Builder(this,"desktop-playback").setSmallIcon(R.drawable.play).setContentTitle(current?.optString("title") ?: "Timbre").setContentText(current?.optString("artist") ?: "").setContentIntent(open).setOngoing(player.playWhenReady).setOnlyAlertOnce(true)
        for((i,action) in listOf("previous","toggle","next").withIndex()) builder.addAction(0,if(action=="toggle")if(player.playWhenReady)"Pause" else "Play" else action.replaceFirstChar { it.uppercase() },PendingIntent.getService(this,i,Intent(this,DesktopService::class.java).setAction(action),flags))
        return builder.build()
    }
    private fun notification() { if(started||player.playWhenReady) { foreground();getSystemService(NotificationManager::class.java).notify(410,buildNotification()) } }
    override fun onStartCommand(intent: Intent?,flags: Int,startId: Int): Int { intent?.action?.let { event("transport",it) };return START_NOT_STICKY }
    override fun onDestroy() { scope.cancel();mediaSession.release();player.release();web.destroy();super.onDestroy() }
}
