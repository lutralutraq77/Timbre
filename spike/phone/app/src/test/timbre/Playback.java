package test.timbre;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.media.AudioAttributes;
import android.media.AudioFocusRequest;
import android.media.AudioManager;
import android.media.MediaMetadata;
import android.media.session.MediaSession;
import android.media.session.PlaybackState;
import android.net.wifi.WifiManager;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.os.PowerManager;
import android.os.SystemClock;

/** Keeps the app alive and awake while it plays, and puts the buttons on the lock screen. The sound itself is all Rust. */
public final class Playback extends Service {
    private final Handler clock = new Handler(Looper.getMainLooper());
    private MediaSession session;
    private PowerManager.WakeLock awake;
    private WifiManager.WifiLock wifi;
    private AudioFocusRequest focus;
    private String heard = "";
    private String gaps = "0.00";
    private boolean pausedByCall;
    private long off;

    private final BroadcastReceiver events = new BroadcastReceiver() {
        @Override public void onReceive(Context context, Intent intent) {
            if (AudioManager.ACTION_AUDIO_BECOMING_NOISY.equals(intent.getAction())) { Core.note("headphones gone"); Core.pause(true); }
            else if (Intent.ACTION_SCREEN_OFF.equals(intent.getAction())) {
                off = SystemClock.elapsedRealtime();
                Core.note("screen off");
                clock.postDelayed(() -> Core.note("a minute after the screen went off, " + Main.memory()), 60000);
            }
            else Core.note("screen on" + (off == 0 ? "" : " after " + (SystemClock.elapsedRealtime() - off) / 1000 + " s off"));
        }
    };

    @Override public void onCreate() {
        Core.start(this);
        getSystemService(NotificationManager.class).createNotificationChannel(new NotificationChannel("play", "Playing", NotificationManager.IMPORTANCE_LOW));
        session = new MediaSession(this, "test");
        session.setCallback(new MediaSession.Callback() {
            @Override public void onPlay() { Core.note("lock screen: play"); Core.pause(false); }
            @Override public void onPause() { Core.note("lock screen: pause"); Core.pause(true); }
            @Override public void onSkipToNext() { Core.note("lock screen: next"); Core.next(); }
        });
        session.setActive(true);
        awake = getSystemService(PowerManager.class).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "timbre:test");
        wifi = getSystemService(WifiManager.class).createWifiLock(WifiManager.WIFI_MODE_FULL_HIGH_PERF, "timbre:test");
        IntentFilter filter = new IntentFilter(Intent.ACTION_SCREEN_OFF);
        filter.addAction(Intent.ACTION_SCREEN_ON);
        filter.addAction(AudioManager.ACTION_AUDIO_BECOMING_NOISY);
        registerReceiver(events, filter);
        focus = new AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
            .setAudioAttributes(new AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA).setContentType(AudioAttributes.CONTENT_TYPE_MUSIC).build())
            .setOnAudioFocusChangeListener(change -> {
                if (change == AudioManager.AUDIOFOCUS_GAIN) { if (pausedByCall) Core.pause(false); pausedByCall = false; }
                else if (change != AudioManager.AUDIOFOCUS_LOSS_TRANSIENT_CAN_DUCK) {
                    Core.note("another app wants the sound");
                    pausedByCall = change == AudioManager.AUDIOFOCUS_LOSS_TRANSIENT;
                    Core.pause(true);
                }
            }).build();
    }

    @Override public int onStartCommand(Intent intent, int flags, int id) {
        if (intent == null || "stop".equals(intent.getAction())) { stopSelf(); return START_NOT_STICKY; }
        startForeground(1, notification("Starting"));
        awake.acquire();
        wifi.acquire();
        getSystemService(AudioManager.class).requestAudioFocus(focus);
        heard = "";
        Core.play(intent.getStringExtra("list"));
        clock.removeCallbacksAndMessages(null);
        look();
        return START_NOT_STICKY;
    }

    private void look() {
        clock.postDelayed(this::look, 1000);
        String[] status = Core.status().split("\t");
        if (status.length < 5) return;
        boolean paused = status[3].equals("true");
        session.setPlaybackState(new PlaybackState.Builder()
            .setActions(PlaybackState.ACTION_PLAY | PlaybackState.ACTION_PAUSE | PlaybackState.ACTION_PLAY_PAUSE | PlaybackState.ACTION_SKIP_TO_NEXT)
            .setState(paused ? PlaybackState.STATE_PAUSED : PlaybackState.STATE_PLAYING, Long.parseLong(status[2]) * 1000, 1).build());
        if (heard.equals(status[0])) { gaps = status[4]; return; }
        Core.note("HEARD " + status[0] + ". " + status[1] + (getSystemService(PowerManager.class).isInteractive() ? ", screen on" : ", SCREEN OFF") + ", gaps until now " + status[4] + " s (" + gaps + " s a second ago)");
        heard = status[0];
        Core.note(Main.memory());
        session.setMetadata(new MediaMetadata.Builder().putString(MediaMetadata.METADATA_KEY_TITLE, status[1]).putString(MediaMetadata.METADATA_KEY_ARTIST, "Timbre Rust test").build());
        getSystemService(NotificationManager.class).notify(1, notification(status[1]));
    }

    private Notification notification(String text) {
        return new Notification.Builder(this, "play").setSmallIcon(android.R.drawable.ic_media_play).setContentTitle(text).setContentText("Timbre Rust test").setOngoing(true)
            .setContentIntent(PendingIntent.getActivity(this, 0, new Intent(this, Main.class), PendingIntent.FLAG_IMMUTABLE))
            .setStyle(new Notification.MediaStyle().setMediaSession(session.getSessionToken())).build();
    }

    @Override public void onDestroy() {
        clock.removeCallbacksAndMessages(null);
        Core.stop();
        getSystemService(AudioManager.class).abandonAudioFocusRequest(focus);
        unregisterReceiver(events);
        if (awake.isHeld()) awake.release();
        if (wifi.isHeld()) wifi.release();
        session.release();
    }

    @Override public IBinder onBind(Intent intent) { return null; }
}
