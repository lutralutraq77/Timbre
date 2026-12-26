package app.n_zik.android.timbre.desktop

import android.app.*
import android.content.*
import android.net.Uri
import android.os.*
import android.webkit.*
import androidx.media3.common.*
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.DefaultDataSource
import androidx.media3.exoplayer.ExoPlayer
import androidx.webkit.WebViewAssetLoader
import app.n_zik.android.R
import app.n_zik.android.download.utils.MyDownloadHelper
import app.n_zik.android.playback.services.createDataSourceFactory
import app.n_zik.android.playback.services.desktopStreamRefused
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
    lateinit var web: DesktopWebView
    private lateinit var player: ExoPlayer
    private lateinit var songs: DesktopSongSource.Factory
    lateinit var storage: DesktopStorage
    val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private val tracks = ConcurrentHashMap<String, JSONObject>()
    private lateinit var mediaSession: android.media.session.MediaSession
    private val sleepTimer = DesktopSleepTimer()
    private val silence = DesktopSilence()
    private lateinit var handover: DesktopHandover
    private var lastSleepState = ""
    private var artwork: android.graphics.Bitmap? = null
    private var artworkJob: Job? = null
    private var playbackError: JSONObject? = null
    private var sourceVersion = 0
    private var sourceEpoch = 0
    private var queueRevision = 0
    private class QueueEntry(val track: JSONObject, var index: Int)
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
        handover = DesktopHandover(this)
        val loader = WebViewAssetLoader.Builder().addPathHandler("/assets/", WebViewAssetLoader.AssetsPathHandler(this)).addPathHandler("/covers/",WebViewAssetLoader.InternalStoragePathHandler(this,storage.coverDir)).build()
        WebView.setWebContentsDebuggingEnabled(app.n_zik.android.BuildConfig.DEBUG)
        web = DesktopWebView(this)
        // A WebView is white until its page draws.
        web.setBackgroundColor(androidx.core.content.ContextCompat.getColor(this,R.color.timbre_window))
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
        songs = DesktopSongSource.Factory(DefaultDataSource.Factory(this, MyDownloadHelper.createDataSourceFactory()), storage::cachedAudio)
        player = DesktopPlayer.create(this, songs)
        player.setAudioAttributes(AudioAttributes.Builder().setUsage(C.USAGE_MEDIA).setContentType(C.AUDIO_CONTENT_TYPE_MUSIC).build(), true)
        mediaSession = android.media.session.MediaSession(this, "Timbre")
        mediaSession.setCallback(object : android.media.session.MediaSession.Callback() {
            override fun onPlay() { transport("play") }
            override fun onPause() { transport("pause") }
            override fun onSkipToNext() { transport("next") }
            override fun onSkipToPrevious() { transport("previous") }
            override fun onSeekTo(position: Long) { player.seekTo(DesktopMediaControls.seekPosition(current,position,player.duration));audio("timeupdate") }
        })
        mediaSession.setSessionActivity(DesktopMediaControls.openApp(this))
        mediaSession.isActive = true
        player.setHandleAudioBecomingNoisy(true)
        // Also keeps Wi-Fi awake, so streamed songs still load with the screen off.
        player.setWakeMode(C.WAKE_MODE_NETWORK)
        player.addListener(object : Player.Listener {
            override fun onMediaItemTransition(item: MediaItem?, reason: Int) {
                if (reason == Player.MEDIA_ITEM_TRANSITION_REASON_PLAYLIST_CHANGED) return
                val entry = item?.localConfiguration?.tag as? QueueEntry ?: return
                val version = ++sourceVersion
                current = entry.track; playbackError = null; loaded = player.duration > 0
                artworkJob?.cancel(); artwork = null
                DesktopMediaControls.metadata(mediaSession, current, null, player.duration)
                loadArtwork(entry.track, version)
                audio("queue-transition")
                notification()
            }
            override fun onPlaybackStateChanged(state: Int) {
                when (state) {
                    Player.STATE_READY -> { DesktopMediaControls.metadata(mediaSession,current,artwork,player.duration);if (!loaded) { loaded = true; audio("loadedmetadata") }; audio("playing");notification() }
                    Player.STATE_BUFFERING -> audio("waiting")
                    Player.STATE_ENDED -> { if(player.playWhenReady)handover.songStopped();audio("ended") }
                }
            }
            override fun onPlayWhenReadyChanged(value: Boolean, reason: Int) {
                if (reason == Player.PLAY_WHEN_READY_CHANGE_REASON_END_OF_MEDIA_ITEM) updateSleepTimer(true)
                audio(if(value) "play" else "pause"); notification()
            }
            override fun onPlayerError(error: PlaybackException) = failed(error)
        })
        scope.launch {
            withContext(Dispatchers.IO) { MyDownloadHelper.getDownloadManager(this@DesktopService) }
            web.loadUrl("https://appassets.androidplatform.net/assets/timbre/index.html")
            while (isActive) {
                delay(500)
                if (silence.tooLong(SystemClock.elapsedRealtime(), player) { streamUrlCache[it] != null || storage.cachedAudio(it) != null }) {
                    failed(PlaybackException("The song did not arrive", null, PlaybackException.ERROR_CODE_TIMEOUT))
                    player.stop()
                }
                audio("timeupdate")
            }
        }
    }
    fun hasBegun(id: String) = songs.hasBegun(id, playing = current?.optString("id"))
    private fun failed(error: PlaybackException) {
        if (player.playWhenReady) handover.songStopped()
        val id = player.currentMediaItem?.mediaId.orEmpty()
        DesktopPlayer.refusedAddress(error)?.let { desktopStreamRefused(id, it) }
        playbackError = DesktopPlayer.failure(error, storage.cachedAudio(id) != null)
        audio("error")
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
    private fun updateSleepTimer(mediaBoundary: Boolean = false): Boolean {
        val chapterEnd=current?.optDouble("endTime",0.0) ?: 0.0
        val ended=mediaBoundary || player.playbackState==Player.STATE_ENDED || (chapterEnd>0&&player.currentPosition>=chapterEnd*1000)
        val expired=sleepTimer.advance(SystemClock.elapsedRealtime(),player.playWhenReady,ended)
        if(expired){player.pause();player.setPauseAtEndOfMediaItems(false)}
        val value=JSONObject().put("seconds",(sleepTimer.remainingMillis+999)/1000).put("atEnd",sleepTimer.atEnd).put("expired",expired)
        val key=value.toString();if(key!=lastSleepState){lastSleepState=key;event("sleep-timer",value)}
        return expired
    }
    private fun audio(type: String) {
        val slept=updateSleepTimer()
        if(slept&&type=="ended")return
        val duration = if(player.duration>0) player.duration/1000.0 else 0.0
        val held=handover.held
        DesktopMediaControls.playback(mediaSession,current,player.currentPosition,player.duration,player.playWhenReady||held,held||player.playbackState==Player.STATE_BUFFERING,!held&&player.playbackState==Player.STATE_ENDED,if(held)null else playbackError?.getString("message"))
        val value = JSONObject().put("epoch",sourceEpoch).put("src",player.currentMediaItem?.mediaId?.let { "timbre:$it" } ?: "").put("type",type).put("state",JSONObject().put("paused",!player.playWhenReady || player.playbackState==Player.STATE_ENDED).put("currentTime",player.currentPosition/1000.0).put("duration",duration).put("error",playbackError ?: JSONObject.NULL))
        if(type=="queue-transition") {
            val entry=player.currentMediaItem?.localConfiguration?.tag as? QueueEntry
            val next=if(player.hasNextMediaItem())player.getMediaItemAt(player.nextMediaItemIndex).localConfiguration?.tag as? QueueEntry else null
            value.put("index",entry?.index ?: -1).put("id",player.currentMediaItem?.mediaId).put("nextIndex",next?.index ?: -1)
        }
        event("audio",value)
    }
    private suspend fun awaitNetwork(patience: Long): Boolean {
        val network=getSystemService(android.net.ConnectivityManager::class.java)
        return withTimeoutOrNull(patience) { while(network.activeNetwork==null)delay(2000);true } ?: false
    }

    private fun queueItem(track: JSONObject, index: Int): MediaItem = MediaItem.Builder()
        .setMediaId(track.getString("id")).setCustomCacheKey(track.getString("id"))
        .setUri(storage.playbackUri(track)).setTag(QueueEntry(track,index))
        .setMediaMetadata(MediaMetadata.Builder().setTitle(track.optString("title")).setArtist(track.optString("artist")).build())
        .build()

    private fun loadArtwork(track: JSONObject, version: Int) {
        artworkJob=scope.launch {
            val bitmap=withContext(Dispatchers.IO){storage.artwork(track)}
            if(version==sourceVersion){artwork=bitmap;DesktopMediaControls.metadata(mediaSession,current,artwork,if(loaded)player.duration else 0);notification()}
        }
    }

    private suspend fun prepareQueue(plan: JSONObject) {
        val version=sourceVersion
        val revision=++queueRevision
        val src=plan.optString("src")
        if(plan.optInt("epoch")!=sourceEpoch || src!="timbre:${player.currentMediaItem?.mediaId}")return
        val entries=plan.getJSONArray("tracks")
        val items=withContext(Dispatchers.IO){
            (0 until entries.length()).mapNotNull { i ->
                val entry=entries.getJSONObject(i)
                // One missing file must not cost the rest of the queue.
                runCatching { queueItem(entry.getJSONObject("track"),entry.getInt("index")) }.onFailure { Timber.tag("TimbreDesktop").w("Left out of the queue: %s",it.message) }.getOrNull()
            }
        }
        if(version!=sourceVersion || revision!=queueRevision)return
        (player.currentMediaItem?.localConfiguration?.tag as? QueueEntry)?.index=plan.getInt("currentIndex")
        // Editing the tail keeps the current decoder and playback position intact.
        if(player.currentMediaItemIndex>0)player.removeMediaItems(0,player.currentMediaItemIndex)
        if(player.mediaItemCount>1)player.removeMediaItems(1,player.mediaItemCount)
        player.addMediaItems(items)
        player.repeatMode=when(plan.optString("repeat")) {
            "one" -> Player.REPEAT_MODE_ONE
            "all" -> Player.REPEAT_MODE_ALL
            else -> Player.REPEAT_MODE_OFF
        }
    }
    private suspend fun invoke(method: String, args: JSONArray): Any? { return when(method) {
        "book-artwork" -> withContext(Dispatchers.IO) { storage.cover(args.getJSONObject(0)) }
        "sleep-timer" -> {
            val value=args.getJSONObject(0)
            sleepTimer.configure(value.optLong("seconds",0),value.optBoolean("atEnd"),SystemClock.elapsedRealtime(),player.playWhenReady)
            player.setPauseAtEndOfMediaItems(sleepTimer.atEnd)
            lastSleepState="";updateSleepTimer();null
        }
        "load" -> withContext(Dispatchers.IO) { storage.load() }
        "save" -> { stateLock.lock();try { withContext(Dispatchers.IO) { storage.save(args.getJSONObject(0)) } }finally { stateLock.unlock() }; null }
        "video-info" -> withContext(Dispatchers.IO) { storage.videoInfo(args.getString(0)) }
        "http-cancel" -> { storage.cancelHttp(args.getString(0)); null }
        "http" -> withContext(Dispatchers.IO) { storage.http(args.getString(0),args.getJSONObject(1),args.getString(2)) }
        "stream" -> { val track=args.getJSONObject(0); val id=track.getString("id");require(id.startsWith("local:")||id.matches(Regex("[\\w-]{11}")));tracks[id]=track;if(args.optBoolean(1))streamUrlCache.invalidate(id);"timbre:$id" }
        "audio-source" -> { val version=++sourceVersion;sourceEpoch=args.optInt(1);val id=args.getString(0).removePrefix("timbre:"); val track=requireNotNull(tracks[id]); current=track; loaded=false;playbackError=null
            artworkJob?.cancel();artwork=null
            DesktopMediaControls.metadata(mediaSession,current,null,0);notification()
            loadArtwork(track,version)
            val item=withContext(Dispatchers.IO) { queueItem(track,-1) }
            if(version!=sourceVersion)return null
            player.repeatMode=Player.REPEAT_MODE_OFF
            player.setMediaItem(item);player.prepare();null }
        "audio-queue" -> { prepareQueue(args.getJSONObject(0));null }
        "audio-play" -> { player.play();foreground();null }
        "audio-hold" -> { handover.hold(args.getBoolean(0));notification();null }
        "recovery-delay" -> { delay(args.getLong(0).coerceIn(0,60_000));check(awaitNetwork(args.optLong(1,DesktopHandover.OFFLINE_MILLIS).coerceIn(0,DesktopHandover.OFFLINE_MILLIS))) { "No internet connection. Playback stopped." };null }
        "audio-pause" -> { player.pause();null }
        "audio-clear" -> { sourceVersion++;sourceEpoch=args.optInt(0);queueRevision++;loaded=false;playbackError=null;player.stop();player.clearMediaItems();null }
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
        "delete-download" -> storage.deleteDownload(args.getJSONObject(0))
        "cancel-download" -> { jobs[args.getString(0)]?.cancel();null }
        "save-audio" -> backgroundTask { storage.exportOne(args.getJSONObject(0),args.getString(1)) }
        "export-library" -> backgroundTask { storage.exportZip(args.getJSONArray(0),args.getString(1)) }
        "cancel-export" -> { storage.cancelExport();null }
        "saved-storage" -> withContext(Dispatchers.IO) { storage.savedStorage(args.getJSONArray(0)) }
        "cache-status" -> withContext(Dispatchers.IO) { storage.cacheStatus() }
        "cache-limit" -> withContext(Dispatchers.IO) { storage.cacheLimit(args.getInt(0)) }
        "cache-clear" -> withContext(Dispatchers.IO) { storage.clearCache() }
        "cache-track", "warm" -> { val track=args.getJSONObject(0); if(track.optString("kind")!="youtube")true else storage.warm(track) }
        "connections-state" -> storage.connections.state()
        "lastfm-connect" -> storage.connections.connect(args.getString(0),args.getString(1))
        "lastfm-finish" -> storage.connections.finish()
        "lastfm-disconnect" -> storage.connections.disconnect()
        "presence" -> { storage.connections.presence(args.getJSONObject(0));null }
        "update-status" -> JSONObject().put("status","idle").put("message","Timbre Android · desktop interface")
        "check-updates" -> { openUrl("https://github.com/lutralutraq77/Timbre/releases");JSONObject().put("status","idle").put("message","Opened Timbre releases. Install the newest APK to update.") }
        "quit" -> { handover.hold(false);player.pause();activity?.finish();stopSelf();null }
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
        // Android 12 and later refuse to restart this from the background, so keep it between songs.
        val media=player.playWhenReady||handover.held
        web.playing=media
        val data=backgroundOperations>0
        if(!media&&!data) { if(started)stopForeground(STOP_FOREGROUND_DETACH);started=false;return }
        if(Build.VERSION.SDK_INT>=26)getSystemService(NotificationManager::class.java).createNotificationChannel(NotificationChannel("desktop-playback","Timbre playback",NotificationManager.IMPORTANCE_LOW))
        try {
            if(Build.VERSION.SDK_INT>=29) {
                val types=(if(media)android.content.pm.ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK else 0) or (if(data)android.content.pm.ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC else 0)
                startForeground(410,buildNotification(),types)
            }else startForeground(410,buildNotification())
            started=true
        }catch(error: IllegalStateException) {
            // Refused in the background. The song itself can still play.
            Timber.tag("TimbreDesktop").w(error,"Could not keep playback in the foreground")
        }
    }
    private fun buildNotification(): Notification = DesktopMediaControls.notification(this,mediaSession,current,artwork,player.playWhenReady||handover.held)
    private fun transport(action: String) {
        when(action) {
            "pause" -> if(handover.held)event("transport","pause") else player.pause()
            "play" -> if(!player.playWhenReady&&!handover.held) { if(player.playbackState==Player.STATE_READY){player.play();foreground()}else event("transport","toggle") }
            "next" -> if(!DesktopPlayer.skipToNext(player,handover.held))event("transport",action)
            "previous", "toggle" -> event("transport",action)
        }
    }
    private fun notification() { if(started||player.playWhenReady||handover.held) { foreground();getSystemService(NotificationManager::class.java).notify(410,buildNotification()) } }
    override fun onStartCommand(intent: Intent?,flags: Int,startId: Int): Int { intent?.action?.let { transport(it) };return START_NOT_STICKY }
    override fun onDestroy() { storage.cancelAllHttp();scope.cancel();getSystemService(NotificationManager::class.java).cancel(DesktopMediaControls.NOTIFICATION_ID);mediaSession.release();player.release();handover.release();web.destroy();super.onDestroy() }
}
