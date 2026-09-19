package app.n_zik.android.timbre

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import app.it.fast4x.rimusic.ui.components.tab.toolbar.MenuIcon
import app.n_zik.android.R
import app.n_zik.android.colorPalette

internal fun isQueuePopupAction(iconId: Int): Boolean =
    iconId == R.drawable.play_skip_forward || iconId == R.drawable.enqueue || iconId == R.drawable.add_in_playlist

internal fun <T> queuePopupActions(items: List<T>, icon: (T) -> Int): List<T> =
    listOf(R.drawable.play_skip_forward, R.drawable.enqueue, R.drawable.add_in_playlist).mapNotNull { id ->
        items.firstOrNull { icon(it) == id }
    }

/** Keep the song actions visible above either popup menu layout. */
@Composable
internal fun TimbreQueuePopup(actions: List<MenuIcon>, onPlay: (() -> Unit)? = null) {
    Column(Modifier.fillMaxWidth().padding(horizontal = 8.dp)) {
        if (onPlay != null) {
            TextButton(onClick = onPlay, modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp)) {
                Text("Play now", color = colorPalette().text)
            }
        }
        queuePopupActions(actions) { it.iconId }.forEach { action ->
            TextButton(
                onClick = action::onShortClick,
                modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp)
            ) {
                Text(action.menuIconTitle, color = colorPalette().text)
            }
        }
    }
}

/** Selection gestures take priority over opening a song popup. */
internal fun songTapAction(selecting: Boolean, openMenu: (() -> Unit)?, play: () -> Unit): () -> Unit =
    if (selecting) play else openMenu ?: play
