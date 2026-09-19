package app.n_zik.android.timbre

import it.fast4x.innertube.requests.HomePage
import kotlinx.coroutines.CancellationException

/** Retry failures once; a successful feed already includes its continuation pages. */
internal suspend fun <T> loadHomeFeed(fetch: suspend () -> Result<T>): Result<T> {
    var result = fetch()
    if (result.exceptionOrNull() is CancellationException) throw result.exceptionOrNull() as CancellationException
    if (result.isSuccess) return result
    result = fetch()
    if (result.exceptionOrNull() is CancellationException) throw result.exceptionOrNull() as CancellationException
    return result
}

private val dedicatedHomeTitles = listOf(
    "Quick picks",
    "Fresh finds",
    "Old favorites",
    "Mixed for you",
    "Forgotten favorites",
    "Your daily discover",
    "New release",
    "Fresh new music",
    "Albums for you",
    "Today's biggest hits",
    "All hits",
    "Featured playlists",
    "Trending community playlists",
    "From the community",
    "Trending songs for you",
    "Cover",
    "remix",
    "Music videos for you",
    "Live performances",
    "Charts",
    "New albums",
    "Related albums",
    "Similar artists",
    "Playlist you might like",
    "Top music videos",
    "Trending in Shorts",
    "Moods",
    "Genre"
)

/** Select before composition so offscreen rows do not need to render to deduplicate. */
internal fun genericHomeSections(sections: List<HomePage.Section>): List<HomePage.Section> =
    sections.filter { section ->
        section.items.firstOrNull()?.key != null &&
            section.endpoint?.browseId !in setOf(
                "FEmusic_new_releases_albums", "FEmusic_charts", "FEmusic_moods_and_genres"
            ) && dedicatedHomeTitles.none { section.title.contains(it, ignoreCase = true) }
    }.distinctBy { it.title to it.endpoint?.browseId }

internal fun homeSectionKey(section: HomePage.Section): String =
    "generic:${section.title.length}:${section.title}:${section.endpoint?.browseId.orEmpty()}"
