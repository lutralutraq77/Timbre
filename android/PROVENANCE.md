# Timbre Android

Native fork of the supplied N-Zik 8.0.0-dev-20260913 archive (GPL-3.0). Original source remains untouched. Modified 2026-09-16: Timbre identity, simplified native header/settings, music-first defaults and local build support. Legacy packages are unchanged.

Missing modules restored from their upstream repositories, retaining licenses:
- N-Zik-Group/DiscordRPC: 4d3bdabd81376e0bbb8c0da0023ce0c3bc0c82b5
- N-Zik-Group/Next-Visualizer: 5cafc2aa6f46383aec31f22fdd094bcf56240b8f
- N-Zik-Group/Better-Lyrics: ca5760c33f8b38de62d33e185cdbe66c301513d6

Separate application ID io.github.lutralutraq77.timbre allows side-by-side installation with N-Zik. Local debug signing; this does not update an installed N-Zik package. Upstream app-update checks are disabled by default. Android does not include the desktop audiobook/export additions.

1.1.0 preview: desktop-matching custom palettes, Home discovery enabled on upgrade, Timbre greeting, and migration/live-feed tests. Existing native recommendation services reused.

1.1.2 preview (2026-09-19): bounded download transfer workers with idle timeout;
separate coroutine preparation/progress dispatcher. Existing streaming, offline
downloads and native Enqueue actions retained. Nine Timbre tests pass. New source
is in app.n_zik.android only; legacy Kotlin packages and database schemas unchanged.
