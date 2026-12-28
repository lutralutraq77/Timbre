package app.n_zik.android.timbre.desktop

import android.content.Intent
import androidx.core.content.FileProvider
import android.net.Uri
import android.provider.DocumentsContract
import android.provider.OpenableColumns
import android.util.AtomicFile
import androidx.media3.common.util.UnstableApi
import app.n_zik.android.playback.services.REFUSED_ADDRESS
import app.n_zik.android.playback.services.desktopStreamRefused
import app.n_zik.android.playback.services.refusedByYouTube
import app.n_zik.android.playback.services.resolveDesktopStream
import app.n_zik.android.core.database.Database
import com.arthenica.ffmpegkit.FFmpegKit
import com.arthenica.ffmpegkit.FFprobeKit
import com.arthenica.ffmpegkit.ReturnCode
import it.fast4x.innertube.utils.AUDIO_PING_SECONDS
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import okhttp3.MediaType.Companion.toMediaType
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.util.UUID
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicBoolean
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream

@UnstableApi
class DesktopStorage(private val host: DesktopService) {
    private val directory=File(host.filesDir,"desktop").apply { mkdirs() }
    val coverDir=File(directory,"covers").apply { mkdirs() }
    private val audioDir=File(directory,"audio").apply { mkdirs() }
    private val cacheDir=File(host.cacheDir,"desktop-audio").apply { mkdirs() }
    private val stateFile=AtomicFile(File(directory,"library.json"))
    private val mapFile=AtomicFile(File(directory,"files.json"))
    private val files=ConcurrentHashMap<String,String>()
    private var state=JSONObject()
    private val exportLock=Mutex()
    private val downloadLock=Mutex()
    private val downloadFile=AtomicFile(File(directory,"downloads.json"))
    private val downloads=JSONObject()
    private val exportCancelled=AtomicBoolean(false)
    @Volatile private var exportSession: Long? = null
    private val warming=ConcurrentHashMap<String,Job>()
    private val refused=ConcurrentHashMap.newKeySet<String>()
    private val prefs=host.getSharedPreferences("desktop",0)
    val connections=DesktopConnections(host)
    private val httpClient=desktopHttpClient()
    private val audioClient=desktopHttpClient(AUDIO_PING_SECONDS)
    init { runCatching { val saved=JSONObject(String(downloadFile.readFully()));saved.keys().forEach { downloads.put(it,saved.getJSONObject(it)) } };runCatching { val map=JSONObject(String(mapFile.readFully()));map.keys().forEach { files[it]=map.getString(it) } } }
    private fun atomic(file: AtomicFile,value: JSONObject) { val stream=file.startWrite();try { stream.write(value.toString().toByteArray());file.finishWrite(stream) }catch(e:Exception){file.failWrite(stream);throw e} }
    @Synchronized private fun register(id: String,file: File) { files[id]=file.absolutePath;atomic(mapFile,JSONObject(files.toMap())) }
    @Synchronized fun save(value: JSONObject) { require(value.toString().length<8_000_000);atomic(stateFile,value);state=JSONObject(value.toString()) }
    suspend fun load(): JSONObject {
        if(stateFile.baseFile.exists()) { state=JSONObject(String(stateFile.readFully()));return JSONObject(state.toString()) }
        val library=JSONArray();val favorites=JSONArray();val playlists=JSONArray()
        fun convert(song: app.it.fast4x.rimusic.models.Song): JSONObject? {
            val local=song.id.matches(Regex("local:[0-9]+"))
            if(!local&&!song.id.matches(Regex("[\\w-]{11}")))return null
            if(local)files[song.id]="content://media/external/audio/media/${song.id.removePrefix("local:")}"
            return JSONObject().put("id",song.id).put("kind",if(local)"local" else "youtube").put("title",song.title).put("artist",song.artistsText ?: "Unknown artist").put("duration",song.durationText?.split(":")?.fold(0.0){n,v->n*60+(v.toDoubleOrNull()?:0.0)} ?: 0.0).put("artwork",song.thumbnailUrl ?: "https://i.ytimg.com/vi/${song.id}/hqdefault.jpg")
        }
        Database.songTable.all(limit=10000).first().forEach { convert(it)?.let(library::put) }
        Database.songTable.allFavorites(limit=10000).first().forEach { convert(it)?.let(favorites::put) }
        Database.playlistTable.allAsPreview(limit=1000).first().forEach { preview ->
            val songs=JSONArray();Database.songPlaylistMapTable.allSongsOf(preview.playlist.id).first().forEach { convert(it)?.let(songs::put) }
            playlists.put(JSONObject().put("id","native:${preview.playlist.id}").put("name",preview.playlist.name).put("tracks",songs))
        }
        state=JSONObject().put("library",library).put("favourites",favorites).put("playlists",playlists).put("queue",JSONArray()).put("index",-1).put("searchHistory",JSONArray()).put("settings",JSONObject().put("volume",0.7).put("autoplay",true).put("shuffle",false).put("repeat","off")).put("timbre",JSONObject().put("theme","Dark"))
        atomic(mapFile,JSONObject(files.toMap()));save(state);return JSONObject(state.toString())
    }
    fun videoInfo(id: String): JSONObject {
        require(id.matches(Regex("[\\w-]{11}")))
        val request=Request.Builder().url("https://www.youtube.com/oembed?url=https://www.youtube.com/watch?v=$id&format=json").build()
        return httpClient.newCall(request).execute().use { response ->
            check(response.isSuccessful) { "Song details are unavailable" }
            val data=JSONObject(response.body?.string() ?: "{}")
            JSONObject().put("id",id).put("kind","youtube").put("title",data.getString("title")).put("artist",data.optString("author_name")).put("duration",0).put("artwork","https://i.ytimg.com/vi/$id/hqdefault.jpg")
        }
    }
    private val httpRequests = DesktopHttpRequests()
    fun cancelHttp(token: String) = httpRequests.cancel(token)
    fun cancelAllHttp() = httpRequests.cancelAll()
    fun http(url: String, options: JSONObject, token: String): JSONObject {
        val uri=Uri.parse(url);require(uri.scheme=="https"&&uri.host=="music.youtube.com") { "Blocked network destination" }
        val builder=Request.Builder().url(url).header("User-Agent","Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/148.0.0.0 Safari/537.36")
        val headers=options.optJSONObject("headers") ?: JSONObject()
        headers.keys().forEach { key -> if(key.lowercase() in listOf("user-agent","content-type","origin"))builder.header(key,headers.getString(key)) }
        if(options.optString("method")=="POST")builder.post(options.optString("body").toRequestBody("application/json".toMediaType()))
        require(token.length in 1..100)
        val call = httpClient.newCall(builder.build())
        httpRequests.register(token, call::cancel)
        try { call.execute().use { response ->
            val body=response.body ?: error("Empty response")
            require(body.contentLength()<=8_000_000) { "Response too large" }
            val data=body.byteStream().readLimited(8_000_001);require(data.size<=8_000_000)
            return JSONObject().put("status",response.code).put("body",String(data))
        } } finally { httpRequests.finish(token) }
    }
    fun playbackUri(track: JSONObject): Uri {
        val id=track.getString("id")
        if(track.optString("kind")=="local") {
            val location=requireNotNull(files[id]) { "Import this local file again." }
            if(location.startsWith("content://"))return Uri.parse(location)
            return Uri.fromFile(File(location).also { require(it.exists()) { "Import this local file again." } })
        }
        require(id.matches(Regex("[\\w-]{11}")))
        return cachedAudio(id)?.let(Uri::fromFile) ?: Uri.parse("https://www.youtube.com/watch?v=$id")
    }
    fun cover(track: JSONObject): String {
        val id=track.optString("id");val location=files[id] ?: return ""
        val name=java.security.MessageDigest.getInstance("SHA-256").digest(location.toByteArray()).joinToString(""){"%02x".format(it)}+".jpg"
        val file=File(coverDir,name)
        if(!file.exists()) {
            val bitmap=artwork(track) ?: return ""
            file.outputStream().use { check(bitmap.compress(android.graphics.Bitmap.CompressFormat.JPEG,85,it)) }
        }
        return "https://appassets.androidplatform.net/covers/$name"
    }
    fun artwork(track: JSONObject): android.graphics.Bitmap? = runCatching {
        val bytes=if(track.optString("kind")=="local") {
            val location=files[track.optString("id")] ?: return null
            val reader=android.media.MediaMetadataRetriever()
            try { if(location.startsWith("content://"))reader.setDataSource(host,Uri.parse(location))else reader.setDataSource(location);reader.embeddedPicture }finally{reader.release()}
        }else {
            val url=track.optString("artwork");val uri=Uri.parse(url)
            if(uri.scheme!="https"||uri.host !in setOf("i.ytimg.com","lh3.googleusercontent.com","yt3.ggpht.com","yt3.googleusercontent.com"))return null
            httpClient.newCall(Request.Builder().url(url).build()).execute().use { response ->
                if(!response.isSuccessful)return null
                response.body?.byteStream()?.use { it.readLimited(4_000_001) }
            }
        } ?: return null
        if(bytes.size>4_000_000)return null
        DesktopArtwork.decode(bytes)
    }.getOrNull()
    private fun displayName(uri: Uri): String = host.contentResolver.query(uri,arrayOf(OpenableColumns.DISPLAY_NAME),null,null,null)?.use { if(it.moveToFirst())it.getString(0) else null } ?: "Audio"
    suspend fun importFiles(folder: Boolean,books: Boolean): JSONArray {
        val intent=if(folder)Intent(Intent.ACTION_OPEN_DOCUMENT_TREE) else Intent(Intent.ACTION_OPEN_DOCUMENT).setType("*/*").addCategory(Intent.CATEGORY_OPENABLE).putExtra(Intent.EXTRA_ALLOW_MULTIPLE,true).putExtra(Intent.EXTRA_MIME_TYPES,arrayOf("audio/*","video/mp4","application/ogg","application/octet-stream"))
        val result=host.pick(intent) ?: return JSONArray()
        return withContext(Dispatchers.IO) {
            val uris=mutableListOf<Uri>()
            if(folder) {
                val root=requireNotNull(result.data)
                fun walk(id: String,depth: Int) { require(depth<32&&uris.size<10000) { "Folder is too large" }
                    val children=DocumentsContract.buildChildDocumentsUriUsingTree(root,id)
                    host.contentResolver.query(children,arrayOf(DocumentsContract.Document.COLUMN_DOCUMENT_ID,DocumentsContract.Document.COLUMN_MIME_TYPE),null,null,null)?.use { cursor -> while(cursor.moveToNext()) { val child=cursor.getString(0);if(cursor.getString(1)==DocumentsContract.Document.MIME_TYPE_DIR)walk(child,depth+1) else uris.add(DocumentsContract.buildDocumentUriUsingTree(root,child)) } }
                };walk(DocumentsContract.getTreeDocumentId(root),0)
            } else { result.clipData?.let { clip -> for(i in 0 until clip.itemCount)uris.add(clip.getItemAt(i).uri) } ?: result.data?.let(uris::add) }
            val tracks=JSONArray()
            for(uri in uris.take(2000)) { val name=displayName(uri);if(!name.matches(Regex(".*\\.(mp3|m4a|m4b|mp4|flac|ogg|opus|wav|aac|webm)",RegexOption.IGNORE_CASE)))continue
                val file=File(audioDir,"${UUID.randomUUID()}.${name.substringAfterLast('.')}")
                try { host.contentResolver.openInputStream(uri)?.use { input -> file.outputStream().use { input.copyTo(it) } } ?: error("Cannot open $name")
                    metadata(file,name,books).forEach { tracks.put(it) }
                }catch(e:Exception){file.delete();throw e}
            };tracks
        }
    }
    private fun metadata(file: File,name: String,books: Boolean): List<JSONObject> {
        val session=FFprobeKit.executeWithArguments(arrayOf("-v","quiet","-show_format","-show_streams","-show_chapters","-of","json",file.absolutePath))
        val data=runCatching { JSONObject(session.output ?: "{}") }.getOrDefault(JSONObject());val format=data.optJSONObject("format") ?: JSONObject();val rawTags=format.optJSONObject("tags") ?: JSONObject();val tags=JSONObject();rawTags.keys().forEach { tags.put(it.lowercase(),rawTags.get(it)) };val streams=data.optJSONArray("streams") ?: JSONArray();val audio=(0 until streams.length()).map{streams.getJSONObject(it)}.firstOrNull{it.optString("codec_type")=="audio"} ?: JSONObject()
        val id="local:${UUID.randomUUID()}";register(id,file)
        val base=JSONObject().put("id",id).put("kind","local").put("title",tags.optString("title",name.substringBeforeLast('.'))).put("artist",tags.optString("artist",tags.optString("author","Unknown artist"))).put("album",tags.optString("album")).put("duration",format.optDouble("duration",0.0)).put("format",file.extension.uppercase()).put("size",file.length()).put("bitrate",format.optLong("bit_rate")).put("sampleRate",audio.optInt("sample_rate")).put("channels",audio.optInt("channels")).put("year",tags.optString("date").take(4).toIntOrNull() ?: 0).put("trackNumber",tags.optString("track").substringBefore('/').toIntOrNull() ?: 0).put("book",books||file.extension.equals("m4b",true)||tags.optString("genre").contains("audiobook",true)).put("narrator",tags.optString("narrator",tags.optString("composer"))).put("description",tags.optString("description")).put("added",System.currentTimeMillis())
        base.put("artwork",cover(base))
        val chapters=data.optJSONArray("chapters") ?: JSONArray()
        if(!base.optBoolean("book")||chapters.length()==0)return listOf(base)
        return (0 until chapters.length()).mapNotNull { i -> val chapter=chapters.getJSONObject(i);val start=chapter.optDouble("start_time",0.0);val end=chapter.optDouble("end_time",0.0);if(end<=start)null else { val chapterId="$id:chapter:$i";register(chapterId,file);JSONObject(base.toString()).put("id",chapterId).put("album",tags.optString("album",base.getString("title"))).put("title",chapter.optJSONObject("tags")?.optString("title") ?: "Chapter ${i+1}").put("trackNumber",i+1).put("startTime",start).put("endTime",end).put("duration",end-start) } }
    }
    fun details(track: JSONObject): JSONObject = JSONObject(track.toString()).put("path",files[track.optString("id")] ?: "")
    @Synchronized fun tree(): JSONArray { val result=JSONArray();val library=state.optJSONArray("library") ?: JSONArray();for(i in 0 until library.length()){val id=library.getJSONObject(i).optString("id");files[id]?.let{result.put(JSONObject().put("id",id).put("file",it))}};return result }
    suspend fun share(track: JSONObject) {
        val file=exportSource(track,"Original")
        val uri=FileProvider.getUriForFile(host,host.packageName+".fileprovider",file)
        val intent=Intent(Intent.ACTION_SEND).setType("audio/*").putExtra(Intent.EXTRA_STREAM,uri).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        requireNotNull(host.activity) { "Open Timbre to share audio." }.startActivity(Intent.createChooser(intent,"Share audio"))
    }
    private suspend fun fetchAudio(track: JSONObject,destination: File,progress: Boolean) = withContext(Dispatchers.IO) {
        val id=track.getString("id");require(id.matches(Regex("[\\w-]{11}")))
        val entry=resolveDesktopStream(id);val partial=File(destination.parentFile,destination.name+"-${UUID.randomUUID()}.part")
        try { var offset=0L;var total=-1L
            partial.outputStream().use { output ->
                do {
                    currentCoroutineContext().ensureActive()
                    val request=Request.Builder().url(entry.url);entry.requestHeaders.forEach { (k,v)->request.header(k,v) };request.header("Range","bytes=$offset-${offset+262143}")
                    audioClient.newCall(request.build()).execute().use { response ->
                        if(response.code in REFUSED_ADDRESS)desktopStreamRefused(id,entry.url,host.songs.hasBegun(id))
                        require(response.isSuccessful) { "Audio download failed (${response.code})" }
                        require(offset==0L||response.code==206) { "Server did not resume the download" }
                        total=response.header("Content-Range")?.substringAfterLast('/')?.toLongOrNull() ?: if(response.code==200)response.body?.contentLength() ?: -1 else -1
                        var received=0L
                        requireNotNull(response.body).byteStream().use { input -> val buffer=ByteArray(32768);while(true){currentCoroutineContext().ensureActive();val n=input.read(buffer);if(n<0)break;output.write(buffer,0,n);received+=n;if(destination.parentFile==cacheDir)check(offset+received<=prefs.getInt("cacheMb",512)*1048576L) { "Track exceeds offline cache limit" };if(progress)host.event("download-progress",JSONObject().put("id",id).put("received",offset+received).put("total",total.coerceAtLeast(0))) } }
                        require(received>0) { "Empty audio response" };offset+=received
                        if(response.code==200)total=offset
                        require(total>0) { "Missing audio length" }
                    }
                }while(offset<total)
            }
            currentCoroutineContext().ensureActive()
            require(partial.renameTo(destination)) { "Could not save downloaded audio" }
        }finally { partial.delete() }
    }
    @Synchronized private fun existingDownload(sourceId: String): JSONObject? {
        val candidates=mutableListOf<JSONObject>()
        downloads.optJSONObject(sourceId)?.let(candidates::add)
        val library=state.optJSONArray("library") ?: JSONArray()
        for(index in 0 until library.length())library.optJSONObject(index)?.let(candidates::add)
        return candidates.firstOrNull { item ->
            item.optBoolean("downloaded") && item.optString("sourceId")==sourceId &&
                files[item.optString("id")]?.let { File(it).isFile }==true
        }?.let { JSONObject(it.toString()) }
    }
    suspend fun download(track: JSONObject): JSONObject = downloadLock.withLock {
        val id=track.getString("id");require(id.matches(Regex("[\\w-]{11}")))
        existingDownload(id)?.let { return@withLock it }
        var file=File(audioDir,"download-$id.m4a")
        try {
            val cached=File(cacheDir,"$id.audio")
            if(cached.exists())withContext(Dispatchers.IO){cached.copyTo(file,true)} else fetchAudio(track,file,true)
            val local=withContext(Dispatchers.IO){
                val bytes=file.inputStream().use{it.readLimited(12)}
                if(bytes.size>=4&&bytes[0]==0x1a.toByte()&&bytes[1]==0x45.toByte()) {
                    val actual=File(audioDir,file.nameWithoutExtension+".webm")
                    require(file.renameTo(actual));file=actual
                }
                metadata(file,track.getString("title"),false).first().put("title",track.getString("title")).put("artist",track.optString("artist")).put("downloaded",true).put("sourceId",id).put("artistId",track.optString("artistId")).put("sourceArtwork",track.optString("artwork")).also {
                    if(track.optString("album").isNotBlank())it.put("album",track.optString("album"))
                    if(it.optString("artwork").isBlank())it.put("artwork",track.optString("artwork"))
                    synchronized(this@DesktopStorage) { downloads.put(id,it);atomic(downloadFile,downloads) }
                }
            }
            local
        }catch(e:Exception){file.delete();throw e}
    }
    suspend fun deleteDownload(track: JSONObject): String = downloadLock.withLock {
        withContext(Dispatchers.IO) {
            synchronized(this@DesktopStorage) {
                val id=track.getString("id")
                val library=state.optJSONArray("library") ?: JSONArray()
                val stored=(0 until library.length()).mapNotNull { library.optJSONObject(it) }.firstOrNull { it.optString("id")==id }
                    ?: downloads.keys().asSequence().map { downloads.getJSONObject(it) }.firstOrNull { it.optString("id")==id }
                require(stored?.optBoolean("downloaded")==true) { "Only songs downloaded by Timbre can be deleted." }
                val location=requireNotNull(files[id]) { "Download is no longer available." }
                val file=File(location).canonicalFile
                require(file.parentFile==audioDir.canonicalFile) { "This file is not a Timbre download." }
                check(!file.exists()||file.delete()) { "Could not delete this download. Try again." }
                files.remove(id);atomic(mapFile,JSONObject(files.toMap()))
                val sourceId=stored.optString("sourceId")
                if(downloads.optJSONObject(sourceId)?.optString("id")==id)downloads.remove(sourceId)
                atomic(downloadFile,downloads)
                // Remove the missing file from persisted lists even if the UI closes before saving.
                fun remove(list: JSONArray): JSONArray = JSONArray().also { result ->
                    for(index in 0 until list.length())list.optJSONObject(index)?.takeIf { it.optString("id")!=id }?.let(result::put)
                }
                val queue=state.optJSONArray("queue") ?: JSONArray()
                val oldIndex=state.optInt("index",-1)
                val before=(0 until oldIndex.coerceAtMost(queue.length())).count { queue.optJSONObject(it)?.optString("id")==id }
                state.put("queue",remove(queue)).put("index",(oldIndex-before).coerceAtMost(state.getJSONArray("queue").length()-1))
                for(key in listOf("library","favourites"))state.put(key,remove(state.optJSONArray(key) ?: JSONArray()))
                val lists=state.optJSONArray("playlists") ?: JSONArray()
                for(index in 0 until lists.length())lists.optJSONObject(index)?.let { it.put("tracks",remove(it.optJSONArray("tracks") ?: JSONArray())) }
                save(state)
                id
            }
        }
    }
    fun savedStorage(tracks: JSONArray): JSONObject {
        val entries = (0 until tracks.length()).mapNotNull { index ->
            val track = tracks.optJSONObject(index) ?: return@mapNotNull null
            if (track.optString("kind") != "local" || track.optBoolean("book")) return@mapNotNull null
            val location = files[track.optString("id")] ?: return@mapNotNull null
            val size = if (location.startsWith("content://")) {
                runCatching {
                    host.contentResolver.query(Uri.parse(location), arrayOf(OpenableColumns.SIZE), null, null, null)?.use {
                        if (it.moveToFirst() && !it.isNull(0)) it.getLong(0).takeIf { value -> value >= 0 } else null
                    }
                }.getOrNull()
            } else {
                val file = File(location)
                if (!file.isFile) return@mapNotNull null
                file.length()
            }
            DesktopSongStorage.Entry(location, size)
        }
        val usage = DesktopSongStorage.measure(entries)
        val disk = android.os.StatFs(directory.absolutePath)
        return JSONObject().put("bytes", usage.bytes).put("tracks", usage.tracks).put("unknown", usage.unknown)
            .put("totalBytes", disk.totalBytes).put("freeBytes", disk.availableBytes)
    }
    fun cacheStatus(): JSONObject { val entries=cacheDir.listFiles()?.filter{it.extension=="audio"}.orEmpty();return JSONObject().put("bytes",entries.sumOf{it.length()}).put("tracks",entries.size).put("limit",prefs.getInt("cacheMb",512)*1048576L).put("working",warming.size) }
    fun cacheLimit(mb: Int): JSONObject { prefs.edit().putInt("cacheMb",mb.coerceIn(128,4096)).apply();trimCache();return cacheStatus() }
    private fun trimCache() { val entries=cacheDir.listFiles()?.filter{it.extension=="audio"}?.sortedBy{it.lastModified()}.orEmpty();var size=entries.sumOf{it.length()};val limit=prefs.getInt("cacheMb",512)*1048576L;for(file in entries){if(size<=limit)break;size-=file.length();file.delete()} }
    fun clearCache(): JSONObject { warming.values.forEach{it.cancel()};cacheDir.listFiles()?.filter{it.extension=="audio"}?.forEach{it.delete()};return cacheStatus() }
    /** The song being played and the one after it are fetched side by side, as on the desktop. Null when YouTube refuses the song. */
    suspend fun warm(track: JSONObject): Boolean? { val id=track.optString("id");if(!id.matches(Regex("[\\w-]{11}")))return false
        // The oldest copies make room for new ones, which must not cost a song its copy just before it plays.
        cachedAudio(id)?.let{it.setLastModified(System.currentTimeMillis());return true}
        val job=warming[id] ?: run { if(warming.size>=2)return false;refused.remove(id)
            host.scope.launch(start=CoroutineStart.LAZY){try{fetchAudio(track,File(cacheDir,"$id.audio"),false);withContext(Dispatchers.IO){trimCache()}}catch(e:Exception){if(refusedByYouTube(e))refused.add(id)}}.also{warming[id]=it;it.invokeOnCompletion{warming.remove(id)}} }
        job.join();return if(cachedAudio(id)!=null)true else if(id in refused)null else false
    }
    fun cachedAudio(id: String): File? = File(cacheDir,"$id.audio").takeIf { it.isFile }
    fun cancelExport() { exportCancelled.set(true);exportSession?.let { FFmpegKit.cancel(it) } }
    private suspend fun exportSource(track: JSONObject,format: String): File {
        require(format in listOf("Original","MP3 320","Opus 128"));check(!exportCancelled.get()) { "Export cancelled" }
        val location=files[track.getString("id")]
        var file=location?.let { value ->
            if(value.startsWith("content://"))withContext(Dispatchers.IO){
                val uri=Uri.parse(value);val copied=File(audioDir,"${UUID.randomUUID()}.${displayName(uri).substringAfterLast('.',"m4a")}")
                host.contentResolver.openInputStream(uri)?.use{input->copied.outputStream().use{input.copyTo(it)}} ?: error("Import this local file again.")
                register(track.getString("id"),copied);copied
            }else File(value)
        }
        if(file==null){require(track.getString("id").matches(Regex("[\\w-]{11}")));file=File(cacheDir,"${track.getString("id")}.audio");if(!file.exists())fetchAudio(track,file,false)}
        if(format=="Original")return file
        val output=File(host.cacheDir,"timbre-export-${UUID.randomUUID()}.${if(format=="Opus 128")"opus" else "mp3"}")
        val arguments=mutableListOf("-y","-i",file.absolutePath)
        if(track.optDouble("startTime",0.0)>0)arguments.addAll(listOf("-ss",track.optDouble("startTime").toString()))
        if(track.optDouble("endTime",0.0)>0)arguments.addAll(listOf("-t",(track.optDouble("endTime")-track.optDouble("startTime",0.0)).toString()))
        arguments.addAll(listOf("-map","0:a:0","-vn","-c:a",if(format=="Opus 128")"libopus" else "libmp3lame","-b:a",if(format=="Opus 128")"128k" else "320k",output.absolutePath))
        val result=kotlinx.coroutines.suspendCancellableCoroutine<com.arthenica.ffmpegkit.FFmpegSession> { continuation ->
            val session=FFmpegKit.executeWithArgumentsAsync(arguments.toTypedArray()) { completed ->
                if(continuation.isActive)continuation.resumeWith(Result.success(completed))
            }
            exportSession=session.sessionId
            if(exportCancelled.get())FFmpegKit.cancel(session.sessionId)
            continuation.invokeOnCancellation { FFmpegKit.cancel(session.sessionId) }
        }
        exportSession=null
        if(!ReturnCode.isSuccess(result.returnCode)||exportCancelled.get()){output.delete();error("Audio conversion failed or was cancelled")};return output
    }
    private fun extension(file: File): String {
        if(file.extension!="audio")return file.extension
        val header=file.inputStream().use { it.readLimited(4) }
        return if(header.contentEquals(byteArrayOf(0x1a,0x45,0xdf.toByte(),0xa3.toByte())))"webm" else "m4a"
    }
    private fun safe(value: String)=value.replace(Regex("[\\x00-\\x1f/\\\\:*?\"<>|]"),"_").take(100).ifBlank{"Untitled"}
    suspend fun exportOne(track: JSONObject,format: String): String? = exportLock.withLock {
        exportCancelled.set(false);val file=exportSource(track,format)
        try { val ext=withContext(Dispatchers.IO){extension(file)}
            val result=host.pick(Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("audio/*").putExtra(Intent.EXTRA_TITLE,safe(track.optString("title"))+".$ext")) ?: return@withLock null
            val uri=requireNotNull(result.data);withContext(Dispatchers.IO){host.contentResolver.openOutputStream(uri,"wt")?.use{output->file.inputStream().use{it.copyTo(output)}} ?: error("Could not save audio")};uri.toString()
        }finally { if(file.name.startsWith("timbre-export-"))file.delete() }
    }
    /** The lists and settings as they are stored, without any audio and without the Last.fm sign-in. */
    suspend fun copyLibrary(): String? {
        val result=host.pick(Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("application/zip").putExtra(Intent.EXTRA_TITLE,"Timbre library copy.zip")) ?: return null
        val uri=requireNotNull(result.data)
        withContext(Dispatchers.IO) { host.contentResolver.openOutputStream(uri,"wt")?.use { it.write(libraryCopy()) } ?: error("Could not save the copy") }
        return uri.toString()
    }
    @Synchronized private fun libraryCopy(): ByteArray {
        val output=java.io.ByteArrayOutputStream()
        ZipOutputStream(output).use { zip -> for(file in listOf(stateFile,mapFile,downloadFile)) {
            // A list that was never written has no file, but a library always has one.
            val bytes=try { file.readFully() }catch(e: java.io.FileNotFoundException) { if(file===stateFile)throw e;continue }
            zip.putNextEntry(ZipEntry(file.baseFile.name));zip.write(bytes);zip.closeEntry()
        } }
        return output.toByteArray()
    }
    suspend fun exportZip(ids: JSONArray,format: String): String? = exportLock.withLock {
        exportCancelled.set(false)
        val result=host.pick(Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("application/zip").putExtra(Intent.EXTRA_TITLE,"Timbre library.zip")) ?: return@withLock null
        val uri=requireNotNull(result.data);val stage=File(host.cacheDir,"timbre-export-${UUID.randomUUID()}.zip")
        try { withContext(Dispatchers.IO){val library=state.optJSONArray("library") ?: JSONArray();val selected=(0 until ids.length()).map{ids.getString(it)}.toSet();val tracks=(0 until library.length()).map{library.getJSONObject(it)}.filter{it.optString("id") in selected};val seen=mutableSetOf<String>();var count=0
            ZipOutputStream(stage.outputStream()).use { zip -> for(track in tracks){check(!exportCancelled.get()) { "Export cancelled" };val file=exportSource(track,format);try{if(format=="Original"&&!seen.add(file.absolutePath))continue;zip.putNextEntry(ZipEntry("${count+1}-${safe(track.optString("artist"))}-${safe(track.optString("title"))}.${extension(file)}"));file.inputStream().use{it.copyTo(zip)};zip.closeEntry();count++;host.event("export-progress",JSONObject().put("received",count).put("total",tracks.size))}finally{if(file.name.startsWith("timbre-export-"))file.delete()}} }
            check(!exportCancelled.get()) { "Export cancelled" };host.contentResolver.openOutputStream(uri,"wt")?.use{output->stage.inputStream().use{it.copyTo(output)}} ?: error("Could not save ZIP")
        };uri.toString() }finally {stage.delete()}
    }
}

private fun java.io.InputStream.readLimited(limit: Int): ByteArray {
    val output=java.io.ByteArrayOutputStream()
    val buffer=ByteArray(minOf(limit,32768))
    while(output.size()<limit) {
        val size=read(buffer,0,minOf(buffer.size,limit-output.size()))
        if(size<0)break
        output.write(buffer,0,size)
    }
    return output.toByteArray()
}
