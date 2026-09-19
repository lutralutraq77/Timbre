package app.n_zik.android.timbre

import android.content.Context
import app.it.fast4x.rimusic.utils.preferences

/** Defaults apply once; later user customizations are preserved. */
object TimbreDefaults {
    val tabs = listOf("songs", "albums", "artists", "playlists")
    val visibleTools = setOf("sort", "search", "shuffle", "item_selector", "import_menu")

    fun install(context: Context) {
        val prefs = context.preferences
        if (prefs.getBoolean("timbre_defaults_v1", false)) return
        val editor = prefs.edit()
            .putBoolean("timbre_defaults_v1", true)
            .putBoolean("enableQuickPicksPage", false)
            .putString("homeTabsOrder", tabs.joinToString(",", "[", "]") { "\"$it\"" })
            .putInt("homeScreenTabIndex", 0)
            .putString("navigationBarPosition", "Bottom")
            .putString("navigationBarType", "IconAndText")
            .putString("colorPaletteName", "ModernBlack")
            .putString("colorPaletteMode", "Dark")
            .putString("checkUpdateState", "Disabled")
            .putString("seenChangelogsVersion", app.n_zik.android.BuildConfig.VERSION_NAME)
            .putBoolean("showCachedPlaylist", false)
            .putBoolean("showMyTopPlaylist", false)
            .putBoolean("visualizerEnabled", false)
            .putBoolean("showStatsInNavbar", false)
            .putBoolean("showButtonPlayerDiscover", false)
            .putBoolean("showButtonPlayerVideo", false)
            .putBoolean("showButtonPlayerSystemEqualizer", false)
        val tools = app.n_zik.android.components.dialog.settings.HomeSongsToolbarSettingsDialog.allButtonIds
        for (prefix in listOf("all", "favs", "off", "dl", "top", "dev", "disliked")) {
            for (tool in tools) editor.putBoolean("${prefix}_ts_$tool", tool in visibleTools)
        }
        editor.apply()
    }
}
