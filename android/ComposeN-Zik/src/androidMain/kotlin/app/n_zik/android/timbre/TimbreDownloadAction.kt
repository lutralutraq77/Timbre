package app.n_zik.android.timbre

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.media3.common.util.UnstableApi
import androidx.media3.exoplayer.offline.Download
import app.it.fast4x.rimusic.models.Song
import app.n_zik.android.colorPalette
import app.n_zik.android.download.utils.MyDownloadHelper
import app.n_zik.android.playback.services.isLocal

@UnstableApi
internal fun downloadActionLabel(state: Int?): String = when (state) {
    Download.STATE_COMPLETED -> "Remove download"
    Download.STATE_DOWNLOADING, Download.STATE_QUEUED, Download.STATE_RESTARTING -> "Cancel download"
    Download.STATE_REMOVING -> "Removing download…"
    else -> "Download"
}

@UnstableApi
@Composable
internal fun TimbreDownloadAction(song: Song) {
    if (song.isLocal) return
    val context = LocalContext.current
    val download by remember(song.id) { MyDownloadHelper.getDownload(song.id) }
        .collectAsStateWithLifecycle(initialValue = null)
    TextButton(
        onClick = { MyDownloadHelper.handleDownload(context, song, removeIfDownloaded = true) },
        enabled = download?.state != Download.STATE_REMOVING,
        modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp)
    ) {
        Text(downloadActionLabel(download?.state), color = colorPalette().text)
    }
}
