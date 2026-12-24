package app.n_zik.android.timbre.desktop

import android.content.Context
import android.view.View
import android.webkit.WebView

/**
 * The shared interface also chooses the next song, so it has to keep running during playback.
 * Chromium freezes a hidden page after a minute or more unless the page itself makes sound,
 * and ours never does because Android plays the audio. While [playing], the page is therefore
 * not told that its window is hidden. Without playback it sleeps as usual.
 */
class DesktopWebView(context: Context) : WebView(context) {
    private var windowState: Int? = null
    var playing = false
        set(value) {
            if (field == value) return
            field = value
            windowState?.let { super.onWindowVisibilityChanged(if (value) View.VISIBLE else it) }
        }

    override fun onWindowVisibilityChanged(visibility: Int) {
        windowState = visibility
        super.onWindowVisibilityChanged(if (playing) View.VISIBLE else visibility)
    }
}
