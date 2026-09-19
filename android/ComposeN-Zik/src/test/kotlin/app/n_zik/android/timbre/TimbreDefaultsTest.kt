package app.n_zik.android.timbre

import android.content.Context
import android.content.SharedPreferences
import io.mockk.every
import io.mockk.mockk
import io.mockk.verify
import org.junit.jupiter.api.Test

class TimbreDefaultsTest {
    @Test
    fun `reopening Timbre preserves the user's customized preferences`() {
        val context = mockk<Context>()
        val preferences = mockk<SharedPreferences>()
        every { context.getSharedPreferences("preferences", Context.MODE_PRIVATE) } returns preferences
        every { preferences.getBoolean("timbre_defaults_v1", false) } returns true

        TimbreDefaults.install(context)

        verify(exactly = 0) { preferences.edit() }
    }
}
