package test.timbre;

import android.app.Activity;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Debug;
import android.os.Handler;
import android.os.Looper;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.util.zip.ZipEntry;
import java.util.zip.ZipInputStream;

public final class Main extends Activity {
    private final Handler clock = new Handler(Looper.getMainLooper());
    private TextView now, log;

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        Core.start(this);
        LinearLayout page = new LinearLayout(this);
        page.setOrientation(LinearLayout.VERTICAL);
        int edge = (int) (16 * getResources().getDisplayMetrics().density);
        page.setPadding(edge, edge, edge, edge);
        page.setFitsSystemWindows(true);
        button(page, "1. Test the engine (100 songs, no sound)", () -> { Core.testEngine(songs()); });
        button(page, "2. Play songs, then turn the screen off", () -> startForegroundService(new Intent(this, Playback.class).setAction("play").putExtra("list", songs())));
        button(page, "Next song", Core::next);
        button(page, "Stop playing", () -> startService(new Intent(this, Playback.class).setAction("stop")));
        button(page, "3. Look at the screens written in Rust", () -> startActivity(new Intent(this, Screens.class)));
        button(page, "4. Open a copy of my library", () -> startActivityForResult(
            new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*"), 4));
        button(page, "Share the results", () -> startActivity(Intent.createChooser(
            new Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, results()), "Share the results")));
        now = new TextView(this);
        now.setPadding(0, edge, 0, edge);
        page.addView(now);
        ScrollView scroll = new ScrollView(this);
        log = new TextView(this);
        log.setTextSize(12);
        log.setTextIsSelectable(true);
        scroll.addView(log);
        page.addView(scroll);
        setContentView(page);
        if (Build.VERSION.SDK_INT >= 33 && checkSelfPermission("android.permission.POST_NOTIFICATIONS") != PackageManager.PERMISSION_GRANTED)
            requestPermissions(new String[] {"android.permission.POST_NOTIFICATIONS"}, 1);
        if (getIntent().getBooleanExtra("play", false))
            startForegroundService(new Intent(this, Playback.class).setAction("play").putExtra("list", songs()));
        if (getIntent().getData() != null) openLibrary(getIntent().getData());
        if (getIntent().getBooleanExtra("screens", false)) startActivity(new Intent(this, Screens.class));
        if (getIntent().getBooleanExtra("engine", false)) Core.testEngine(songs());
    }

    @SuppressWarnings("deprecation") @Override protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        if (request == 4 && result == RESULT_OK && data != null && data.getData() != null) openLibrary(data.getData());
    }

    /** Unpacks the three lists that today's Timbre saved, has Rust read them, and throws them away again. */
    private void openLibrary(Uri copy) {
        File folder = new File(getCacheDir(), "library");
        File[] lists = {new File(folder, "library.json"), new File(folder, "files.json"), new File(folder, "downloads.json")};
        folder.mkdirs();
        for (File list : lists) list.delete();
        try (ZipInputStream zip = new ZipInputStream(getContentResolver().openInputStream(copy))) {
            for (ZipEntry entry; (entry = zip.getNextEntry()) != null; )
                for (File list : lists) if (list.getName().equals(entry.getName())) try (FileOutputStream out = new FileOutputStream(list)) {
                    byte[] piece = new byte[8192];
                    for (int n; (n = zip.read(piece)) > 0; ) out.write(piece, 0, n);
                }
            Core.openLibrary(folder.getPath());
        } catch (java.io.IOException | RuntimeException e) { Core.note("TEST 4: NOT OPENED: " + e); }
        for (File list : lists) list.delete();
    }

    @Override protected void onResume() { super.onResume(); show(); }
    @Override protected void onPause() { super.onPause(); clock.removeCallbacksAndMessages(null); }

    private void show() {
        String[] status = Core.status().split("\t");
        now.setText(status.length < 5 ? "Nothing is playing" : status[0] + ". " + status[1] + ", " + status[2] + " s" + (status[3].equals("true") ? ", paused" : "") + "\nGaps so far: " + status[4] + " s");
        String[] lines = Core.report().split("\n");
        StringBuilder newestFirst = new StringBuilder();
        for (int i = lines.length - 1; i >= 0; i--) newestFirst.append(lines[i]).append('\n');
        if (!newestFirst.toString().contentEquals(log.getText())) log.setText(newestFirst);
        clock.postDelayed(this::show, 1000);
    }

    private String results() {
        return Core.report() + "\nstatus: " + Core.status().replace('\t', ' ') + "\n" + memory();
    }

    /** What the app's own process uses, and on what. */
    static String memory() {
        Debug.MemoryInfo memory = new Debug.MemoryInfo();
        Debug.getMemoryInfo(memory);
        StringBuilder parts = new StringBuilder("memory: " + memory.getTotalPss() / 1024 + " MB");
        for (String part : new String[] {"java-heap", "native-heap", "code", "stack", "graphics", "private-other", "system"})
            parts.append(", ").append(part).append(' ').append(Integer.parseInt(memory.getMemoryStat("summary." + part)) / 1024);
        return parts.toString();
    }

    /** The list that comes with the app, or songs.txt in the app's own folder, for trying it without YouTube. */
    private String songs() {
        File own = new File(getFilesDir(), "songs.txt");
        try (InputStream in = own.exists() ? new FileInputStream(own) : getAssets().open("songs.txt")) {
            ByteArrayOutputStream all = new ByteArrayOutputStream();
            byte[] piece = new byte[8192];
            for (int n; (n = in.read(piece)) > 0; ) all.write(piece, 0, n);
            return new String(all.toByteArray(), StandardCharsets.UTF_8);
        } catch (java.io.IOException e) { throw new RuntimeException(e); }
    }

    private void button(LinearLayout page, String text, Runnable work) {
        Button button = new Button(this);
        button.setText(text);
        button.setAllCaps(false);
        button.setOnClickListener(view -> { Core.note("pressed: " + text); work.run(); });
        page.addView(button);
    }
}
