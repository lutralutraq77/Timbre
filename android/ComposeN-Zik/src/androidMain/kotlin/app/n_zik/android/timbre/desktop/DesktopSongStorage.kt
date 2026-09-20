package app.n_zik.android.timbre.desktop

internal object DesktopSongStorage {
    data class Entry(val location: String, val bytes: Long?)
    data class Usage(val bytes: Long, val tracks: Int, val unknown: Int)

    fun measure(entries: List<Entry>): Usage {
        val unique = entries.distinctBy { it.location }
        return Usage(unique.sumOf { it.bytes?.coerceAtLeast(0) ?: 0 }, unique.size, unique.count { it.bytes == null })
    }
}
