package timbre;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.view.View;
import android.view.WindowInsets;
import android.webkit.JavascriptInterface;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.FrameLayout;
import android.widget.TextView;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.util.Collections;
import java.util.Map;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.zip.ZipEntry;
import java.util.zip.ZipInputStream;
import org.json.JSONObject;

/** Shows the screens of rust/ui, and carries their questions to the core. */
public final class Main extends Activity {
    /** The address that covers have in today's library */
    private static final String HOST = "appassets.androidplatform.net";
    /** Where YouTube Music keeps its pictures */
    static final java.util.List<String> PICTURES = java.util.Arrays.asList("i.ytimg.com", "lh3.googleusercontent.com", "yt3.ggpht.com", "yt3.googleusercontent.com");
    private static final int COPY = 4;
    /** Enough for the artists' photos and a search beside them */
    private final ExecutorService answers = Executors.newFixedThreadPool(8);
    private final Files files = new Files(this, answers);
    private WebView web;
    private boolean loaded, visible;
    private FrameLayout page;
    private String shared;

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        String problem = Core.begin(this);
        page = new FrameLayout(this);
        page.setBackgroundColor(0xff1e1e1e);
        setContentView(page);
        if (Build.VERSION.SDK_INT >= 30) page.setOnApplyWindowInsetsListener((view, insets) -> {
            android.graphics.Insets edge = insets.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout() | WindowInsets.Type.ime());
            view.setPadding(edge.left, edge.top, edge.right, edge.bottom);
            return WindowInsets.CONSUMED;
        });
        if (problem != null) {
            TextView text = new TextView(this);
            text.setTextColor(0xffffffff);
            text.setPadding(48, 48, 48, 48);
            text.setText("Timbre could not start.\n\n" + problem);
            page.addView(text);
            page = null;
            return;
        }
        show();
        if (Build.VERSION.SDK_INT >= 33 && checkSelfPermission("android.permission.POST_NOTIFICATIONS") != PackageManager.PERMISSION_GRANTED)
            requestPermissions(new String[] {"android.permission.POST_NOTIFICATIONS"}, 1);
        if (state == null) handle(getIntent());
    }

    private void show() {
        web = new WebView(this);
        web.getSettings().setJavaScriptEnabled(true);
        web.getSettings().setAllowFileAccess(false);
        web.getSettings().setAllowContentAccess(false);
        web.setBackgroundColor(0xff1e1e1e);
        web.addJavascriptInterface(new Bridge(), "TimbreCore");
        web.setWebViewClient(new Pages());
        page.addView(web);
        web.loadUrl("https://" + HOST + "/index.html");
    }

    @Override protected void onNewIntent(Intent intent) { super.onNewIntent(intent); handle(intent); }

    /** The entries of the menu on the app's icon, and a file that is opened with the app or shared to it */
    @SuppressWarnings("deprecation") private void handle(Intent intent) {
        String action = intent.getAction() == null ? "" : intent.getAction();
        if (action.equals("timbre.COPY")) {
            try { startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*"), COPY); }
            catch (android.content.ActivityNotFoundException e) { say("This phone has no app to choose a file with."); }
        } else if (intent.getStringExtra(Intent.EXTRA_TEXT) != null) search(intent.getStringExtra(Intent.EXTRA_TEXT));
        else if (action.equals(Intent.ACTION_VIEW) && intent.getData() != null) {
            String kind = intent.getData().getScheme();
            if ("content".equals(kind) || "file".equals(kind)) ask(intent.getData());
            else search(intent.getDataString());
        }
        else if (action.equals(Intent.ACTION_SEND) && intent.getParcelableExtra(Intent.EXTRA_STREAM) instanceof Uri) ask(intent.getParcelableExtra(Intent.EXTRA_STREAM));
    }

    /** A YouTube link, or words that another app shared. What comes before the page is there waits for it. */
    private void search(String words) {
        if (words.length() > 300 || web == null) return;
        if (!loaded) { shared = words; return; }
        web.evaluateJavascript("(()=>{let n=0;const t=setInterval(()=>{if(window.timbreOpen){clearInterval(t);window.timbreOpen(" + JSONObject.quote(words) + ")}else if(++n>200)clearInterval(t)},100)})()", null);
    }

    @SuppressWarnings("deprecation") @Override protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        if (files.result(request, result, data)) return;
        if (request == COPY && result == RESULT_OK && data != null && data.getData() != null) ask(data.getData());
    }

    private void ask(Uri copy) {
        if (page == null) return; // Timbre could not start
        new AlertDialog.Builder(this).setTitle("Use this library?")
            .setMessage("The lists and settings in this file replace the ones in this app.")
            .setNegativeButton("Cancel", null)
            .setPositiveButton("Use it", (dialog, button) -> answers.execute(() -> {
                String answer = open(copy);
                runOnUiThread(() -> { say(answer); if (web != null) web.reload(); });
            })).show();
    }

    /** Unpacks the three lists that today's Timbre saved, and lets the core take them over. */
    private String open(Uri copy) {
        File folder = new File(getCacheDir(), "library");
        File[] lists = {new File(folder, "library.json"), new File(folder, "files.json"), new File(folder, "downloads.json")};
        folder.mkdirs();
        try {
            for (File list : lists) list.delete();
            try (ZipInputStream zip = new ZipInputStream(getContentResolver().openInputStream(copy))) {
                for (ZipEntry entry; (entry = zip.getNextEntry()) != null; )
                    for (File list : lists) if (list.getName().equals(entry.getName())) try (FileOutputStream out = new FileOutputStream(list)) {
                        byte[] piece = new byte[8192];
                        long left = 200_000_000;
                        for (int n; (n = zip.read(piece)) > 0; ) {
                            if ((left -= n) < 0) throw new IOException("it is too large");
                            out.write(piece, 0, n);
                        }
                    }
            }
            if (!lists[0].exists()) return "This file is not a copy of a Timbre library.";
            String answer = Core.takeOver(folder.getPath());
            if (answer.startsWith("!")) return answer.substring(1);
            return "Your library is here";
        } catch (IOException | RuntimeException e) {
            return "Could not open this file: " + e.getMessage();
        } finally { for (File list : lists) list.delete(); }
    }

    private void say(String text) {
        if (isFinishing() || isDestroyed()) return;
        new AlertDialog.Builder(this).setMessage(text).setPositiveButton("OK", null).show();
    }

    /** What the page may call. Android runs these on a thread of its own. */
    private final class Bridge {
        @JavascriptInterface public String tell(String name, String about) {
            if (name.equals("quit")) {
                runOnUiThread(() -> { stopService(new Intent(Main.this, Playback.class)); finishAndRemoveTask(); });
                name = "pause";
                about = "true";
            }
            if (name.equals("version")) return "=" + JSONObject.quote(version(Main.this));
            if (name.equals("releases")) { open("https://github.com/lutralutraq77/Timbre/releases"); return "=null"; }
            if (name.equals("lastfmDisconnect")) { Vault.forget(Main.this); return Core.lastfmAccount(""); }
            String answer = Core.tell(name, about);
            if (!name.equals("state")) runOnUiThread(() -> Playback.look(Main.this));
            return answer;
        }

        @JavascriptInterface public void ask(int number, String name, String about) {
            java.util.function.Consumer<String> reply = answer ->
                runOnUiThread(() -> { if (web != null) web.evaluateJavascript("timbreAnswer(" + number + "," + JSONObject.quote(answer) + ")", null); });
            answers.execute(() -> {
                if (files.ask(name, about, reply)) return;
                reply.accept(name.equals("lastfmConnect") ? connect(about) : name.equals("lastfmFinish") ? finishConnecting() : Core.ask(name, about));
            });
        }

        private String connect(String about) {
            try {
                JSONObject keys = new JSONObject(about);
                String answer = Core.lastfmConnect(keys.getString("key"), keys.getString("secret"));
                if (answer.startsWith("!")) return answer;
                open(new org.json.JSONArray("[" + answer.substring(1) + "]").getString(0));
                return "=null";
            } catch (org.json.JSONException e) { return "!Timbre didn't understand itself."; }
        }

        private String finishConnecting() {
            String answer = Core.lastfmFinish();
            if (answer.startsWith("!")) return answer;
            try { Vault.keep(Main.this, answer.substring(1)); return "=null"; }
            catch (java.security.GeneralSecurityException | IOException e) { return "!Connected, but only until Timbre closes: this phone could not keep the account."; }
        }

        private void open(String address) {
            runOnUiThread(() -> {
                try { startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(address))); }
                catch (android.content.ActivityNotFoundException e) { say("This phone has no browser."); }
            });
        }
    }

    /** The page comes out of the app, and the page can't go anywhere else. */
    private final class Pages extends WebViewClient {
        @Override public WebResourceResponse shouldInterceptRequest(WebView view, WebResourceRequest request) {
            if (!HOST.equals(request.getUrl().getHost())) return null; // covers from the internet
            String path = request.getUrl().getPath();
            String kind = path.endsWith(".js") ? "text/javascript" : path.endsWith(".wasm") ? "application/wasm" : path.endsWith(".css") ? "text/css"
                : path.endsWith(".woff2") ? "font/woff2" : path.startsWith("/covers/") ? "image/*" : "text/html";
            try {
                InputStream file;
                if (path.startsWith("/covers/")) {
                    File covers = new File(Core.library(Main.this), "covers"), cover = new File(covers, path.substring(8)).getCanonicalFile();
                    if (!covers.getCanonicalFile().equals(cover.getParentFile())) throw new IOException("outside the covers");
                    file = new FileInputStream(cover);
                } else file = getAssets().open("screens" + path);
                return new WebResourceResponse(kind, kind.startsWith("text/") ? "utf-8" : null, 200, "OK", rules(), file);
            } catch (IOException e) { return new WebResourceResponse("text/plain", "utf-8", 404, "Not found", Collections.emptyMap(), null); }
        }

        @Override public void onPageFinished(WebView view, String address) {
            loaded = true;
            if (shared != null) search(shared);
            shared = null;
        }

        // Android ends the part that draws the page when memory is short. Without this the app would end too, and the music with it.
        @Override public boolean onRenderProcessGone(WebView view, android.webkit.RenderProcessGoneDetail detail) {
            if (view == web) { web = null; loaded = false; }
            if (view.getParent() != null) ((FrameLayout) view.getParent()).removeView((View) view);
            view.destroy();
            if (visible && web == null) show();
            return true;
        }

        @Override public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) { return true; }

        private Map<String, String> rules() {
            // Web views from before 2022 don't know the narrower word for running Rust
            String run = chromium() >= 97 ? "'wasm-unsafe-eval'" : "'unsafe-eval'";
            return Collections.singletonMap("Content-Security-Policy", "default-src 'none'; script-src 'self' " + run
                + "; style-src 'self' 'unsafe-inline'; font-src 'self'; connect-src 'self'; img-src 'self' https://" + String.join(" https://", PICTURES) + " data:; base-uri 'none'; form-action 'none'");
        }
    }

    private static int chromium() {
        try { return Integer.parseInt(WebView.getCurrentWebViewPackage().versionName.split("\\.")[0]); }
        catch (RuntimeException e) { return 0; }
    }

    static String version(Context context) {
        try { return context.getPackageManager().getPackageInfo(context.getPackageName(), 0).versionName; }
        catch (PackageManager.NameNotFoundException e) { return "?"; }
    }

    /** Closes what is open on the page first, as today's app does. */
    @SuppressWarnings("deprecation") @Override public void onBackPressed() {
        if (web == null) { finish(); return; }
        web.evaluateJavascript("window.timbreBack && window.timbreBack()", done -> { if (!"true".equals(done)) moveTaskToBack(true); });
    }

    // The page has nothing to do while nobody looks at it: the core plays on without it
    @Override protected void onStop() {
        super.onStop();
        visible = false;
        if (page == null) return;
        if (web != null) { web.onPause(); web.pauseTimers(); }
        answers.execute(Core::save);
    }
    @Override protected void onStart() {
        super.onStart();
        visible = true;
        if (web == null && page != null) show();
        if (web != null) { web.resumeTimers(); web.onResume(); }
    }

    @Override protected void onDestroy() {
        if (web != null) { WebView old = web; web = null; ((FrameLayout) old.getParent()).removeView((View) old); old.destroy(); }
        answers.shutdown();
        super.onDestroy();
    }
}
