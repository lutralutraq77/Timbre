package test.timbre;

import android.app.Activity;
import android.os.Bundle;
import android.os.SystemClock;
import android.view.WindowInsets;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import java.io.IOException;

/** Shows the screens of rust/ui: Rust, drawn by Android's web view. */
public final class Screens extends Activity {
    private WebView web;

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        long started = SystemClock.elapsedRealtime();
        web = new WebView(this);
        web.getSettings().setJavaScriptEnabled(true);
        web.setBackgroundColor(0xff1e1e1e);
        if (android.os.Build.VERSION.SDK_INT >= 30) web.setOnApplyWindowInsetsListener((view, insets) -> {
            android.graphics.Insets edge = insets.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.ime());
            ((android.view.View) view.getParent()).setPadding(edge.left, edge.top, edge.right, edge.bottom);
            return WindowInsets.CONSUMED;
        });
        web.setWebViewClient(new WebViewClient() {
            @Override public WebResourceResponse shouldInterceptRequest(WebView view, WebResourceRequest request) {
                if (!"screens.invalid".equals(request.getUrl().getHost())) return null;
                String path = request.getUrl().getPath();
                String kind = path.endsWith(".js") ? "text/javascript" : path.endsWith(".wasm") ? "application/wasm" : path.endsWith(".css") ? "text/css" : path.endsWith(".woff2") ? "font/woff2" : "text/html";
                try { return new WebResourceResponse(kind, kind.startsWith("text/") ? "utf-8" : null, getAssets().open("screens" + path)); }
                catch (IOException e) { return new WebResourceResponse("text/plain", "utf-8", 404, "Not found", null, null); }
            }
            @Override public void onPageFinished(WebView view, String url) {
                Core.note("TEST 3: screens loaded after " + (SystemClock.elapsedRealtime() - started) + " ms, web view " + WebView.getCurrentWebViewPackage().versionName);
            }
        });
        android.widget.FrameLayout page = new android.widget.FrameLayout(this);
        page.setBackgroundColor(0xff1e1e1e);
        page.addView(web);
        setContentView(page);
        web.loadUrl("https://screens.invalid/index.html");
    }

    /** Closes what is open on the page first, as today's app does. */
    @SuppressWarnings("deprecation") @Override public void onBackPressed() {
        web.evaluateJavascript("window.timbreBack && window.timbreBack()", done -> { if (!"true".equals(done)) finish(); });
    }

    @Override protected void onPause() {
        super.onPause();
        Core.note("TEST 3: with its screens, without the web view's own process, " + Main.memory());
    }

    @Override protected void onDestroy() { web.destroy(); super.onDestroy(); }
}
