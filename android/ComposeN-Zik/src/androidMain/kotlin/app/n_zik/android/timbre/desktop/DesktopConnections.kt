package app.n_zik.android.timbre.desktop

import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import okhttp3.FormBody
import okhttp3.OkHttpClient
import okhttp3.Request
import org.json.JSONObject
import java.security.KeyStore
import java.security.MessageDigest
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec
import java.util.concurrent.TimeUnit
import androidx.media3.common.util.UnstableApi

@UnstableApi
class DesktopConnections(private val host: DesktopService) {
    private val prefs=host.getSharedPreferences("desktop-connections",0)
    private val client=OkHttpClient.Builder().callTimeout(15,TimeUnit.SECONDS).build()
    private var config=JSONObject()
    private var token: String?=null
    private var listening=""
    private var seconds=0.0
    private var last=0L
    private var start=0L
    private var sent=false
    private var error=""
    init { runCatching { prefs.getString("encrypted",null)?.let { saved -> val bytes=Base64.decode(saved,Base64.NO_WRAP);val cipher=Cipher.getInstance("AES/GCM/NoPadding");cipher.init(Cipher.DECRYPT_MODE,key(),GCMParameterSpec(128,bytes.copyOfRange(0,12)));config=JSONObject(String(cipher.doFinal(bytes.copyOfRange(12,bytes.size)))) } } }
    private fun key(): SecretKey {
        val store=KeyStore.getInstance("AndroidKeyStore").apply{load(null)}
        return (store.getKey("timbre-desktop-connections",null) as? SecretKey) ?: KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES,"AndroidKeyStore").apply { init(KeyGenParameterSpec.Builder("timbre-desktop-connections",KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT).setBlockModes(KeyProperties.BLOCK_MODE_GCM).setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE).build()) }.generateKey()
    }
    private fun save() { val cipher=Cipher.getInstance("AES/GCM/NoPadding");cipher.init(Cipher.ENCRYPT_MODE,key());prefs.edit().putString("encrypted",Base64.encodeToString(cipher.iv+cipher.doFinal(config.toString().toByteArray()),Base64.NO_WRAP)).apply() }
    fun state()=JSONObject().put("lastfm",config.has("session")).put("lastfmName",config.optString("username")).put("lastfmPending",token!=null).put("lastfmError",error).put("discord",false).put("discordOn",false).put("discordStatus","Discord desktop IPC is unavailable on Android")
    private suspend fun request(method: String,values: Map<String,String> = emptyMap()): JSONObject = withContext(Dispatchers.IO) {
        val params=(values+mapOf("method" to method,"api_key" to config.getString("apiKey"))).toSortedMap()
        val signature=MessageDigest.getInstance("MD5").digest((params.entries.joinToString(""){it.key+it.value}+config.getString("apiSecret")).toByteArray()).joinToString(""){"%02x".format(it)}
        val body=FormBody.Builder();params.forEach{(k,v)->body.add(k,v)};body.add("api_sig",signature).add("format","json")
        client.newCall(Request.Builder().url("https://ws.audioscrobbler.com/2.0/").post(body.build()).build()).execute().use { response ->
            check(response.isSuccessful) { "Last.fm is unavailable" };val data=JSONObject(response.body?.string() ?: "{}");check(!data.has("error")) { "Last.fm rejected the request. Approve access and check your credentials." };data
        }
    }
    suspend fun connect(apiKey: String,secret: String): JSONObject { require(apiKey.matches(Regex("[a-fA-F0-9]{32}"))&&secret.matches(Regex("[a-fA-F0-9]{32}"))) { "Enter valid Last.fm application credentials" };config.put("apiKey",apiKey).put("apiSecret",secret);token=request("auth.getToken").getString("token");host.openUrl("https://www.last.fm/api/auth/?api_key=$apiKey&token=$token");return state() }
    suspend fun finish(): JSONObject { val session=request("auth.getSession",mapOf("token" to requireNotNull(token))).getJSONObject("session");config.put("session",session.getString("key")).put("username",session.getString("name"));token=null;withContext(Dispatchers.IO){save()};return state() }
    fun disconnect(): JSONObject { config=JSONObject();token=null;prefs.edit().clear().apply();return state() }
    suspend fun presence(data: JSONObject) {
        val now=System.currentTimeMillis();val track=data.optJSONObject("track")
        if(track==null||!data.optBoolean("playing")){last=now;return}
        if(listening!=track.optString("id")){listening=track.optString("id");seconds=0.0;start=now/1000;last=now;sent=false
            if(config.has("session")&&!track.optBoolean("book"))runCatching{request("track.updateNowPlaying",mapOf("sk" to config.getString("session"),"artist" to track.optString("artist"),"track" to track.optString("title")))}.onFailure{error="Now-playing update failed"}
        }
        seconds+=((now-last)/1000.0).coerceIn(0.0,2.0);last=now;val duration=data.optDouble("duration",0.0)
        if(config.has("session")&&!track.optBoolean("book")&&!sent&&duration>30&&seconds>=minOf(duration/2,240.0)){sent=true;runCatching{request("track.scrobble",mapOf("sk" to config.getString("session"),"artist" to track.optString("artist"),"track" to track.optString("title"),"timestamp" to start.toString()))}.onSuccess{error=""}.onFailure{error="Scrobble failed"}}
    }
}
