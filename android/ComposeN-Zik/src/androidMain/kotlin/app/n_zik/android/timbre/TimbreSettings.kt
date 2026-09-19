package app.n_zik.android.timbre

import androidx.activity.compose.BackHandler
import androidx.compose.animation.ExperimentalAnimationApi
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.ExperimentalTextApi
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.media3.common.util.UnstableApi
import androidx.navigation.NavController
import app.it.fast4x.rimusic.ui.screens.settings.DataSettings
import app.it.fast4x.rimusic.ui.screens.settings.GeneralSettings
import app.it.fast4x.rimusic.ui.screens.settings.SettingsScreen
import app.it.fast4x.rimusic.ui.screens.settings.UiSettings
import app.n_zik.android.colorPalette

@OptIn(ExperimentalFoundationApi::class, ExperimentalAnimationApi::class,
    ExperimentalComposeUiApi::class, ExperimentalTextApi::class)
@UnstableApi
@Composable
fun TimbreSettings(navController: NavController, miniPlayer: @Composable () -> Unit = {}) {
    var page by rememberSaveable { mutableStateOf("") }
    BackHandler(page.isNotEmpty()) { page = "" }
    Column(Modifier.fillMaxSize().background(colorPalette().background0)) {
        if (page.isNotEmpty()) TextButton(onClick = { page = "" }) { Text("Back to settings") }
        when (page) {
            "Playback" -> GeneralSettings(navController = navController)
            "Appearance" -> UiSettings(navController = navController)
            "Library and storage" -> DataSettings()
            "Advanced" -> SettingsScreen(navController = navController, miniPlayer = miniPlayer)
            else -> Column(Modifier.verticalScroll(rememberScrollState()).padding(20.dp)) {
                Text("Settings", fontSize = 26.sp, color = colorPalette().text,
                    modifier = Modifier.padding(bottom = 20.dp))
                listOf(
                    "Playback" to "Audio quality, queue and playback behaviour",
                    "Appearance" to "Theme, text and navigation",
                    "Library and storage" to "Downloads, cache and backup",
                    "Advanced" to "All native N-Zik options and credits"
                ).forEach { (title, detail) ->
                    Column(Modifier.fillMaxWidth().clickable { page = title }.padding(vertical = 18.dp)) {
                        Text(title, fontSize = 18.sp, color = colorPalette().text)
                        Text(detail, color = colorPalette().text.copy(alpha = 0.65f),
                            modifier = Modifier.padding(top = 6.dp))
                    }
                }
                Text("Timbre for Android · Based on N-Zik\nVersion ${app.n_zik.android.BuildConfig.VERSION_NAME} · GPL-3.0\nLocal preview build",
                    color = colorPalette().text.copy(alpha = 0.6f), modifier = Modifier.padding(top = 28.dp))
            }
        }
    }
}
