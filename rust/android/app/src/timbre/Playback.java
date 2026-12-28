package timbre;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.drawable.Icon;
import android.media.AudioAttributes;
import android.media.AudioFocusRequest;
import android.media.AudioManager;
import android.media.MediaMetadata;
import android.media.session.MediaSession;
import android.media.session.PlaybackState;
import android.net.Uri;
import android.net.wifi.WifiManager;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.os.PowerManager;
import android.os.SystemClock;
import java.io.File;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import org.json.JSONException;
import org.json.JSONObject;

/** Keeps the app alive and awake while it plays, and puts the song on the lock screen. The sound itself is all Rust. */
public final class Playback extends Service {
    private static final long PATIENCE = 10 * 60_000;
    private static Playback here;
    private final Handler clock = new Handler(Looper.getMainLooper());
    private final ExecutorService covers = Executors.newSingleThreadExecutor();
    private final Runnable look = this::look;
    private MediaSession session;
    private PowerManager.WakeLock awake;
    private WifiManager.WifiLock wifi;
    private AudioFocusRequest focus;
    private boolean playing, working, pausedByOther;
    private long quietSince = SystemClock.elapsedRealtime();
    private String shown = "", artwork = "";
    private Bitmap cover;

    /** After every button. Starts the service with the first song, while the app is in view, as Android wants it. */
    static void look(Context context) {
        if (here != null) { here.look(); return; }
        JSONObject status = status();
        if (status != null && (status.optBoolean("playing") || status.optBoolean("busy"))) busy(context);
    }

    /** Before work that must go on when the user leaves the app: downloading, importing and exporting */
    static void busy(Context context) { if (here == null) context.startForegroundService(new Intent(context, Playback.class)); }

    private static JSONObject status() {
        String answer = Core.status();
        try { return answer.equals("=null") || answer.startsWith("!") ? null : new JSONObject(answer.substring(1)); }
        catch (JSONException e) { return null; }
    }

    private final BroadcastReceiver events = new BroadcastReceiver() {
        @Override public void onReceive(Context context, Intent intent) {
            if (AudioManager.ACTION_AUDIO_BECOMING_NOISY.equals(intent.getAction())) { Core.note("headphones gone"); press("pause", "true"); }
            else Core.note(Intent.ACTION_SCREEN_OFF.equals(intent.getAction()) ? "screen off" : "screen on");
        }
    };

    @Override public void onCreate() {
        Core.begin(this);
        here = this;
        getSystemService(NotificationManager.class).createNotificationChannel(new NotificationChannel("play", "Playing", NotificationManager.IMPORTANCE_LOW));
        session = new MediaSession(this, "Timbre");
        session.setCallback(new MediaSession.Callback() {
            @Override public void onPlay() { Core.note("lock screen: play"); press("pause", "false"); }
            @Override public void onPause() { Core.note("lock screen: pause"); press("pause", "true"); }
            @Override public void onStop() { press("pause", "true"); }
            @Override public void onSkipToNext() { Core.note("lock screen: next"); press("next", "null"); }
            @Override public void onSkipToPrevious() { Core.note("lock screen: previous"); press("previous", "null"); }
            @Override public void onSeekTo(long place) { press("seek", String.valueOf(place / 1000.0)); }
        });
        session.setSessionActivity(open());
        session.setActive(true);
        awake = getSystemService(PowerManager.class).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "timbre:playing");
        awake.setReferenceCounted(false);
        wifi = getSystemService(WifiManager.class).createWifiLock(WifiManager.WIFI_MODE_FULL_HIGH_PERF, "timbre:playing");
        wifi.setReferenceCounted(false);
        IntentFilter filter = new IntentFilter(Intent.ACTION_SCREEN_OFF);
        filter.addAction(Intent.ACTION_SCREEN_ON);
        filter.addAction(AudioManager.ACTION_AUDIO_BECOMING_NOISY);
        registerReceiver(events, filter);
        focus = new AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
            .setAudioAttributes(new AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA).setContentType(AudioAttributes.CONTENT_TYPE_MUSIC).build())
            .setOnAudioFocusChangeListener(change -> {
                if (change == AudioManager.AUDIOFOCUS_GAIN) { if (pausedByOther) press("pause", "false"); }
                else if (change != AudioManager.AUDIOFOCUS_LOSS_TRANSIENT_CAN_DUCK && playing) {
                    Core.note("another app wants the sound");
                    press("pause", "true");
                    pausedByOther = change == AudioManager.AUDIOFOCUS_LOSS_TRANSIENT;
                }
            }).build();
    }

    @Override public int onStartCommand(Intent intent, int flags, int id) {
        startForeground(1, notification(status()));
        String action = intent == null ? null : intent.getAction();
        if (action != null) press(action, action.equals("pause") ? intent.getStringExtra("about") : "null");
        look();
        return START_NOT_STICKY;
    }

    private void press(String name, String about) {
        Core.tell(name, about);
        look();
    }

    /** Makes the lock screen and the locks follow what the core does. */
    private void look() {
        if (here != this) return;
        clock.removeCallbacks(look);
        JSONObject status = status();
        boolean now = status != null && status.optBoolean("playing"), work = now || status != null && status.optBoolean("busy");
        if (work != working) {
            working = work;
            if (work) { awake.acquire(); wifi.acquire(); }
            else { quietSince = SystemClock.elapsedRealtime(); awake.release(); wifi.release(); }
        }
        if (now != playing) {
            playing = now;
            if (now) {
                pausedByOther = false;
                if (getSystemService(AudioManager.class).requestAudioFocus(focus) == AudioManager.AUDIOFOCUS_REQUEST_FAILED) {
                    Core.note("Android gives the sound to another app");
                    Core.tell("pause", "true");
                }
            } else Core.save();
        }
        // Without a song there is nothing to go on with later
        long patience = status != null && status.has("title") ? PATIENCE : 5000;
        if (status == null || !work && SystemClock.elapsedRealtime() - quietSince > patience) { stopSelf(); return; }
        show(status);
        clock.postDelayed(look, now ? 500 : 2000);
    }

    private void show(JSONObject status) {
        boolean loading = status.optBoolean("loading");
        session.setPlaybackState(new PlaybackState.Builder()
            .setActions(PlaybackState.ACTION_PLAY | PlaybackState.ACTION_PAUSE | PlaybackState.ACTION_PLAY_PAUSE | PlaybackState.ACTION_STOP
                | PlaybackState.ACTION_SKIP_TO_NEXT | PlaybackState.ACTION_SKIP_TO_PREVIOUS | PlaybackState.ACTION_SEEK_TO)
            .setState(!playing ? PlaybackState.STATE_PAUSED : loading ? PlaybackState.STATE_BUFFERING : PlaybackState.STATE_PLAYING, status.optLong("elapsed"), playing && !loading ? 1 : 0).build());
        if (!status.has("title")) return;
        String address = status.optString("artwork");
        if (!address.equals(artwork)) {
            artwork = address;
            cover = null;
            covers.execute(() -> {
                Bitmap found = fetch(address);
                clock.post(() -> { if (address.equals(artwork) && here == this) { cover = found; look(); } });
            });
        }
        String all = status.optString("title") + "\n" + status.optString("artist") + "\n" + status.optString("album") + "\n" + status.optLong("duration") + playing + (cover != null) + address;
        if (all.equals(shown)) return;
        shown = all;
        MediaMetadata.Builder about = new MediaMetadata.Builder()
            .putString(MediaMetadata.METADATA_KEY_MEDIA_ID, status.optString("id"))
            .putString(MediaMetadata.METADATA_KEY_TITLE, status.optString("title"))
            .putString(MediaMetadata.METADATA_KEY_ARTIST, status.optString("artist"))
            .putString(MediaMetadata.METADATA_KEY_ALBUM, status.optString("album"))
            .putLong(MediaMetadata.METADATA_KEY_DURATION, status.optLong("duration"));
        if (cover != null) about.putBitmap(MediaMetadata.METADATA_KEY_ALBUM_ART, cover).putBitmap(MediaMetadata.METADATA_KEY_DISPLAY_ICON, cover);
        session.setMetadata(about.build());
        getSystemService(NotificationManager.class).notify(1, notification(status));
    }

    private Bitmap fetch(String address) {
        try {
            Uri uri = Uri.parse(address);
            byte[] data;
            if ("appassets.androidplatform.net".equals(uri.getHost()))
                data = java.nio.file.Files.readAllBytes(new File(new File(Core.library(this), "covers"), uri.getLastPathSegment()).toPath());
            else if ("https".equals(uri.getScheme()) && Main.PICTURES.contains(uri.getHost())) {
                HttpURLConnection line = (HttpURLConnection) new URL(address).openConnection();
                line.setConnectTimeout(8000);
                line.setReadTimeout(8000);
                try (InputStream in = line.getInputStream(); java.io.ByteArrayOutputStream all = new java.io.ByteArrayOutputStream()) {
                    byte[] piece = new byte[8192];
                    for (int n; (n = in.read(piece)) > 0 && all.size() < 8_000_000; ) all.write(piece, 0, n);
                    data = all.toByteArray();
                } finally { line.disconnect(); }
            } else return null;
            BitmapFactory.Options size = new BitmapFactory.Options();
            size.inJustDecodeBounds = true;
            BitmapFactory.decodeByteArray(data, 0, data.length, size);
            size.inSampleSize = Math.max(1, Math.min(size.outWidth, size.outHeight) / 500);
            size.inJustDecodeBounds = false;
            Bitmap whole = BitmapFactory.decodeByteArray(data, 0, data.length, size);
            // YouTube's still has black bars above and below a wide picture
            int bar = whole != null && address.endsWith("/hqdefault.jpg") ? whole.getHeight() / 8 : 0;
            return bar > 0 ? Bitmap.createBitmap(whole, 0, bar, whole.getWidth(), whole.getHeight() - 2 * bar) : whole;
        } catch (java.io.IOException | RuntimeException e) { return null; }
    }

    private PendingIntent open() {
        return PendingIntent.getActivity(this, 0, new Intent(this, Main.class).setAction(Intent.ACTION_MAIN).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP), PendingIntent.FLAG_IMMUTABLE);
    }

    private Notification.Action button(int icon, String title, String action, String about) {
        Intent press = new Intent(this, Playback.class).setAction(action).putExtra("about", about);
        return new Notification.Action.Builder(Icon.createWithResource(this, icon), title,
            PendingIntent.getForegroundService(this, 0, press, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT)).build();
    }

    private Notification notification(JSONObject status) {
        boolean on = status != null && status.optBoolean("playing");
        return new Notification.Builder(this, "play").setSmallIcon(io.github.lutralutraq77.timbre.rust.R.drawable.note)
            .setContentTitle(status == null || !status.has("title") ? "Timbre is working" : status.optString("title")).setContentText(status == null ? "" : status.optString("artist"))
            .setLargeIcon(cover).setOngoing(on).setOnlyAlertOnce(true).setVisibility(Notification.VISIBILITY_PUBLIC).setContentIntent(open())
            .addAction(button(android.R.drawable.ic_media_previous, "Previous", "previous", null))
            .addAction(on ? button(android.R.drawable.ic_media_pause, "Pause", "pause", "true") : button(android.R.drawable.ic_media_play, "Play", "pause", "false"))
            .addAction(button(android.R.drawable.ic_media_next, "Next", "next", null))
            .setStyle(new Notification.MediaStyle().setMediaSession(session.getSessionToken()).setShowActionsInCompactView(0, 1, 2)).build();
    }

    @Override public void onDestroy() {
        here = null;
        clock.removeCallbacksAndMessages(null);
        Core.tell("pause", "true");
        Core.save();
        covers.shutdownNow();
        getSystemService(AudioManager.class).abandonAudioFocusRequest(focus);
        unregisterReceiver(events);
        awake.release();
        wifi.release();
        session.release();
    }

    @Override public IBinder onBind(Intent intent) { return null; }
}
