package test.timbre;

import android.content.Context;
import java.io.File;

final class Core {
    private static boolean ready;

    static synchronized void start(Context context) {
        if (ready) return;
        String before = Main.memory();
        System.loadLibrary("phone_test");
        // Android 14 and later keep the trusted certificates in a module of their own
        String module = "/apex/com.android.conscrypt/cacerts", older = "/system/etc/security/cacerts";
        init(context.getApplicationContext(), new File(module).isDirectory() ? module + ":" + older : older);
        note("phone: " + android.os.Build.MANUFACTURER + " " + android.os.Build.MODEL + ", Android " + android.os.Build.VERSION.RELEASE
            + " (" + android.os.Build.VERSION.SDK_INT + "), " + android.os.Build.SUPPORTED_ABIS[0]);
        note("before any Rust, " + before);
        note("with the engine ready, " + Main.memory());
        ready = true;
    }

    static native void init(Context context, String certificates);
    static native void testEngine(String list);
    static native void play(String list);
    static native void pause(boolean paused);
    static native void next();
    static native void openLibrary(String folder);
    static native void stop();
    static native String status();
    static native void note(String line);
    static native String report();
}
