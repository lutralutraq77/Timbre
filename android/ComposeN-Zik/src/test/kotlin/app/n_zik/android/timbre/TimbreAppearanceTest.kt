package app.n_zik.android.timbre

import android.content.Context
import android.content.SharedPreferences
import io.mockk.every
import io.mockk.mockk
import io.mockk.verify
import org.junit.jupiter.api.Test

class TimbreAppearanceTest {
    private val context = mockk<Context>()
    private val preferences = mockk<SharedPreferences>()
    private val editor = mockk<SharedPreferences.Editor>(relaxed = true)

    init {
        every { context.getSharedPreferences("preferences", Context.MODE_PRIVATE) } returns preferences
        every { preferences.edit() } returns editor
        every { editor.putBoolean(any(), any()) } returns editor
        every { editor.putString(any(), any()) } returns editor
        every { editor.putInt(any(), any()) } returns editor
    }

    @Test
    fun `previous preview upgrades to discovery and laptop colours without clearing data`() {
        every { preferences.getBoolean("timbre_appearance_v2", false) } returns false
        TimbreAppearance.install(context)
        verify { editor.putBoolean("enableQuickPicksPage", true) }
        verify { editor.putInt("homeScreenTabIndex", 0) }
        verify { editor.putString("homeTabsOrder", "[\"quickpicks\",\"songs\",\"albums\",\"artists\",\"playlists\"]") }
        verify { editor.putString("colorPaletteName", "Customized") }
        verify { editor.putInt("customThemeDark_Background0", 0xff1e1e1e.toInt()) }
        verify { editor.putInt("customThemeDark_accent", 0xff0a84ff.toInt()) }
        verify { editor.putBoolean("timbre_appearance_v2", true) }
        verify { editor.apply() }
        verify(exactly = 0) { editor.clear() }
        verify(exactly = 0) { editor.remove(any()) }
    }

    @Test
    fun `later launches preserve the users theme and home choices`() {
        every { preferences.getBoolean("timbre_appearance_v2", false) } returns true
        TimbreAppearance.install(context)
        verify(exactly = 0) { preferences.edit() }
    }
}
