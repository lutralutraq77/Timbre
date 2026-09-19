package app.n_zik.android.timbre

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.n_zik.android.R
import app.n_zik.android.colorPalette
import java.util.Calendar

@Composable
fun TimbreWelcome() {
    val hour = remember { Calendar.getInstance().get(Calendar.HOUR_OF_DAY) }
    val greeting = when (hour) {
        in 0..11 -> R.string.good_morning
        in 12..17 -> R.string.good_afternoon
        else -> R.string.good_evening
    }
    val palette = colorPalette()
    Column(Modifier.fillMaxWidth().background(Brush.horizontalGradient(listOf(
        palette.background0, palette.accent.copy(alpha = 0.08f)
    ))).padding(horizontal = 20.dp, vertical = 24.dp)) {
        Text(stringResource(R.string.timbre_home_eyebrow), color = palette.textSecondary,
            fontSize = 10.sp, letterSpacing = 2.sp)
        Text(stringResource(greeting), color = palette.text, fontSize = 30.sp,
            fontWeight = FontWeight.SemiBold, modifier = Modifier.padding(top = 12.dp))
        Text(stringResource(R.string.timbre_home_subtitle), color = palette.textSecondary,
            fontSize = 14.sp, modifier = Modifier.padding(top = 12.dp))
    }
}
