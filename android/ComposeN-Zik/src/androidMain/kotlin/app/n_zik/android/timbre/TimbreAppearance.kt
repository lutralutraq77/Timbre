package app.n_zik.android.timbre

import android.content.Context
import app.it.fast4x.rimusic.utils.preferences

/** Apply the requested desktop palette and discovery landing page once per upgrade. */
object TimbreAppearance {
    fun install(context: Context) {
        val preferences = context.preferences
        if (preferences.getBoolean("timbre_appearance_v2", false)) return
        val editor = preferences.edit()
            .putBoolean("timbre_appearance_v2", true)
            .putString("colorPaletteName", "Customized")
            .putString("colorPaletteMode", "Dark")
            .putBoolean("enableQuickPicksPage", true)
            .putString("homeTabsOrder", "[\"quickpicks\",\"songs\",\"albums\",\"artists\",\"playlists\"]")
            .putInt("homeScreenTabIndex", 0)
            .putString("indexNavigationTab", "QuickPics")
            .putString("quickPicksSectionOrder", "[\"tips\",\"moods\",\"mixed_for_you\",\"charts\",\"new_releases\",\"new_albums\",\"playlists_might_like\",\"similar_artists\",\"generic_ytm_sections\"]")
            .putBoolean("showTips", true)
            .putBoolean("showCharts", true)
            .putBoolean("showMoods", true)
            .putBoolean("showGenericYtmSections", true)
        val dark = listOf(0xff1e1e1e, 0xff2c2c2e, 0xff303032, 0xff38383a, 0xff444446,
            0xffffffff, 0xffb3b3b3, 0xff777777, 0xffffffff, 0xff0a84ff)
        val light = listOf(0xffffffff, 0xfff6f6f8, 0xffe6e6eb, 0xffdddddf, 0xffd1d1d6,
            0xff000000, 0xff686868, 0xff999999, 0xff000000, 0xff0068da)
        val names = listOf("Background0", "Background1", "Background2", "Background3", "Background4",
            "Text", "textSecondary", "textDisabled", "iconButtonPlayer", "accent")
        names.forEachIndexed { index, name ->
            editor.putInt("customThemeDark_$name", dark[index].toInt())
            editor.putInt("customThemeLight_$name", light[index].toInt())
        }
        editor.apply()
    }
}
