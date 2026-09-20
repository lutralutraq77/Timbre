package app.n_zik.android.timbre

import android.app.Application
import android.app.Notification
import android.media.MediaMetadata
import android.media.session.MediaSession
import android.media.session.PlaybackState
import androidx.test.core.app.ApplicationProvider
import app.n_zik.android.R
import app.n_zik.android.timbre.desktop.DesktopMediaControls
import io.mockk.every
import io.mockk.mockk
import io.mockk.slot
import org.json.JSONObject
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [33], application = Application::class, manifest = Config.NONE)
class DesktopMediaControlsTest {
    @Test
    fun notificationExposesMediaSessionAndThreeLockScreenControls() {
        val context = ApplicationProvider.getApplicationContext<Application>()
        val session = MediaSession(context, "Timbre test")
        try {
            val track = JSONObject().put("title", "Test song").put("artist", "Artist")
            val playing = DesktopMediaControls.notification(context, session, track, null, true)
            assertEquals(Notification.CATEGORY_TRANSPORT, playing.category)
            assertEquals(Notification.VISIBILITY_PUBLIC, playing.visibility)
            assertEquals("android.app.Notification\$MediaStyle", playing.extras.getString(Notification.EXTRA_TEMPLATE))
            assertEquals(session.sessionToken, playing.extras.getParcelable<MediaSession.Token>(Notification.EXTRA_MEDIA_SESSION))
            assertArrayEquals(intArrayOf(0, 1, 2), playing.extras.getIntArray("android.compactActions"))
            assertEquals(listOf("Previous", "Pause", "Next"), playing.actions.map { it.title.toString() })
            assertEquals(R.drawable.pause, playing.actions[1].icon)
            assertNotNull(playing.actions[1].actionIntent)
            val paused = DesktopMediaControls.notification(context, session, track, null, false)
            assertEquals("Play", paused.actions[1].title)
            assertEquals(R.drawable.play, paused.actions[1].icon)
        } finally { session.release() }
    }

    @Test
    fun chapterTimelineAndSeekingUseChapterRelativePositions() {
        val context = ApplicationProvider.getApplicationContext<Application>()
        val session = mockk<MediaSession>(relaxed = true)
        val metadata = slot<MediaMetadata>()
        val playback = slot<PlaybackState>()
        every { session.setMetadata(capture(metadata)) } returns Unit
        every { session.setPlaybackState(capture(playback)) } returns Unit
        try {
            val chapter = JSONObject().put("id", "chapter").put("title", "Chapter one").put("artist", "Reader").put("startTime", 60).put("endTime", 90)
            DesktopMediaControls.metadata(session, chapter, null, 300000)
            assertEquals(30000L, metadata.captured.getLong(MediaMetadata.METADATA_KEY_DURATION))
            DesktopMediaControls.playback(session, chapter, 65000, 300000, true, false, false, null)
            assertEquals(5000L, playback.captured.position)
            assertEquals(PlaybackState.STATE_PLAYING, playback.captured.state)
            assertEquals(80000L, DesktopMediaControls.seekPosition(chapter, 20000, 300000))
            assertEquals(90000L, DesktopMediaControls.seekPosition(chapter, 50000, 300000))
            DesktopMediaControls.playback(session, chapter, 65000, 300000, true, true, false, null)
            assertEquals(PlaybackState.STATE_BUFFERING, playback.captured.state)
            DesktopMediaControls.playback(session, chapter, 65000, 300000, false, false, false, null)
            assertEquals(PlaybackState.STATE_PAUSED, playback.captured.state)
            assertEquals(0f, playback.captured.playbackSpeed, 0f)
        } finally { session.release() }
    }
}
