package timbre;

import android.content.Context;
import java.io.File;

/** The Rust side of the app. Answers begin with "=", or with "!" and what went wrong. */
final class Core {
    private static String problem;
    private static boolean started;

    /** Null if all went well */
    static synchronized String begin(Context context) {
        if (started) return problem;
        started = true;
        System.loadLibrary("timbre_android");
        // Android 14 and later keep the trusted certificates in a module of their own
        String module = "/apex/com.android.conscrypt/cacerts", older = "/system/etc/security/cacerts";
        String answer = start(context.getApplicationContext(), new File(module).isDirectory() ? module + ":" + older : older,
            library(context).getPath(), context.getCacheDir().getPath());
        problem = answer.startsWith("!") ? answer.substring(1) : null;
        if (problem == null) lastfmAccount(Vault.open(context));
        return problem;
    }

    /** Where today's Timbre keeps its library too */
    static File library(Context context) {
        File folder = new File(context.getFilesDir(), "desktop");
        folder.mkdirs();
        return folder;
    }

    private static native String start(Context context, String certificates, String folder, String scratch);
    static native String tell(String name, String about);
    static native String ask(String name, String about);
    static native String status();
    static native String importFile(int file, String name, boolean book);
    static native String exportName(String song, String format);
    static native String exportSong(int file, String song, String format);
    static native String exportLibrary(int file, String ids, String format);
    static native String copyLibrary(int file);
    static native String lastfmConnect(String key, String secret);
    static native String lastfmFinish();
    static native String lastfmAccount(String account);
    static native String takeOver(String folder);
    static native void save();
}
