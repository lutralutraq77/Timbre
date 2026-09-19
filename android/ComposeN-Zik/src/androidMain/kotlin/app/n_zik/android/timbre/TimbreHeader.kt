package app.n_zik.android.timbre

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.IntOffset
import app.n_zik.android.LocalTopBarOffset
import kotlin.math.roundToInt
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.navigation.NavController
import androidx.navigation.compose.currentBackStackEntryAsState
import app.it.fast4x.rimusic.enums.NavRoutes
import app.n_zik.android.R
import app.n_zik.android.colorPalette

@Composable
fun TimbreHeader(navController: NavController) {
    val offset = LocalTopBarOffset.current
    val entry by navController.currentBackStackEntryAsState()
    val home = entry?.destination?.route?.startsWith(NavRoutes.home.name) != false
    Row(
        Modifier.offset { IntOffset(0, offset.value.roundToInt()) }.fillMaxWidth().background(colorPalette().background1)
            .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Top + WindowInsetsSides.Horizontal))
            .height(64.dp).padding(horizontal = 8.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        if (!home) IconButton(onClick = { navController.popBackStack() }) {
            Icon(painterResource(R.drawable.chevron_back), "Back", tint = colorPalette().text)
        }
        Text("Timbre", color = colorPalette().text, fontSize = 22.sp, fontWeight = FontWeight.SemiBold,
            modifier = Modifier.padding(start = 8.dp))
        Spacer(Modifier.weight(1f))
        IconButton(onClick = { navController.navigate(NavRoutes.search.name) { launchSingleTop = true } }) {
            Icon(painterResource(R.drawable.search), "Search music", tint = colorPalette().text)
        }
        IconButton(onClick = { navController.navigate(NavRoutes.settings.name) { launchSingleTop = true } }) {
            Icon(painterResource(R.drawable.settings), "Settings", tint = colorPalette().text)
        }
    }
}
