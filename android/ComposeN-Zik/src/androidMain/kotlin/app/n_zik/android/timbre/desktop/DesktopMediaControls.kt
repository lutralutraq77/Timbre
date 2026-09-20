package app.n_zik.android.timbre.desktop

import android.app.Notification
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.media.MediaMetadata
import android.media.session.MediaSession
import android.media.session.PlaybackState
import android.os.Build
import app.n_zik.android.R
import org.json.JSONObject

/** Publishes the shared player's state to Android's notification and lock-screen surfaces. */
object DesktopMediaControls {
    const val CHANNEL = "desktop-playback"
    const val NOTIFICATION_ID = 410

    fun openApp(context: Context): PendingIntent = PendingIntent.getActivity(
        context, 0, Intent(context, DesktopActivity::class.java),
        PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
    )

    fun notification(context: Context, session: MediaSession, track: JSONObject?, artwork: Bitmap?, playing: Boolean): Notification {
        val builder = if (Build.VERSION.SDK_INT >= 26) Notification.Builder(context, CHANNEL) else Notification.Builder(context)
        builder.setSmallIcon(R.drawable.play)
            .setContentTitle(track?.optString("title") ?: "Timbre")
            .setContentText(track?.optString("artist") ?: "")
            .setLargeIcon(artwork)
            .setContentIntent(openApp(context))
            .setVisibility(Notification.VISIBILITY_PUBLIC)
            .setCategory(Notification.CATEGORY_TRANSPORT)
            .setShowWhen(false)
            .setOnlyAlertOnce(true)
            .setOngoing(playing)
            .setStyle(Notification.MediaStyle().setMediaSession(session.sessionToken).setShowActionsInCompactView(0, 1, 2))
        val controls = listOf(
            Triple("previous", R.drawable.play_skip_back, "Previous"),
            Triple(if (playing) "pause" else "play", if (playing) R.drawable.pause else R.drawable.play, if (playing) "Pause" else "Play"),
            Triple("next", R.drawable.play_skip_forward, "Next")
        )
        for ((index, control) in controls.withIndex()) {
            val intent = PendingIntent.getService(context, index, Intent(context, DesktopService::class.java).setAction(control.first), PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
            builder.addAction(Notification.Action.Builder(control.second, control.third, intent).build())
        }
        return builder.build()
    }

    fun metadata(session: MediaSession, track: JSONObject?, artwork: Bitmap?, sourceDuration: Long) {
        val builder = MediaMetadata.Builder()
            .putString(MediaMetadata.METADATA_KEY_MEDIA_ID, track?.optString("id"))
            .putString(MediaMetadata.METADATA_KEY_TITLE, track?.optString("title"))
            .putString(MediaMetadata.METADATA_KEY_ARTIST, track?.optString("artist"))
            .putString(MediaMetadata.METADATA_KEY_ALBUM, track?.optString("album"))
            .putLong(MediaMetadata.METADATA_KEY_DURATION, duration(track, sourceDuration))
        if (artwork != null) builder.putBitmap(MediaMetadata.METADATA_KEY_ALBUM_ART, artwork).putBitmap(MediaMetadata.METADATA_KEY_DISPLAY_ICON, artwork)
        session.setMetadata(builder.build())
    }

    fun duration(track: JSONObject?, sourceDuration: Long): Long {
        val end = ((track?.optDouble("endTime", 0.0) ?: 0.0) * 1000).toLong()
        val start = offset(track)
        return if (end > start) end - start else sourceDuration.takeIf { it > 0 } ?: (((track?.optDouble("duration", 0.0) ?: 0.0) * 1000).toLong().coerceAtLeast(0))
    }

    private fun offset(track: JSONObject?): Long = (((track?.optDouble("startTime", 0.0) ?: 0.0) * 1000).toLong()).coerceAtLeast(0)

    fun seekPosition(track: JSONObject?, relative: Long, sourceDuration: Long): Long = offset(track) + relative.coerceIn(0, duration(track, sourceDuration))

    fun playback(session: MediaSession, track: JSONObject?, position: Long, sourceDuration: Long, playing: Boolean, buffering: Boolean, ended: Boolean, error: String?) {
        val state = when {
            error != null -> PlaybackState.STATE_ERROR
            ended -> PlaybackState.STATE_STOPPED
            buffering && playing -> PlaybackState.STATE_BUFFERING
            playing -> PlaybackState.STATE_PLAYING
            else -> PlaybackState.STATE_PAUSED
        }
        val builder = PlaybackState.Builder()
            .setActions(PlaybackState.ACTION_PLAY or PlaybackState.ACTION_PAUSE or PlaybackState.ACTION_PLAY_PAUSE or PlaybackState.ACTION_SKIP_TO_NEXT or PlaybackState.ACTION_SKIP_TO_PREVIOUS or PlaybackState.ACTION_SEEK_TO)
            .setState(state, (position - offset(track)).coerceIn(0, duration(track, sourceDuration)), if (state == PlaybackState.STATE_PLAYING) 1f else 0f)
        if (error != null) builder.setErrorMessage(error)
        session.setPlaybackState(builder.build())
    }
}
