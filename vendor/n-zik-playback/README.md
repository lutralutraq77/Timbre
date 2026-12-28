# N-Zik playback host port

Source: supplied N-Zik 8.0.0-dev-20260913 archive (GPL-3.0).

`po_token.html` is copied unchanged from `ComposeN-Zik/src/androidMain/assets/po_token.html`.

Musical's `src/nzik-tokens.cjs` adapts `PoTokenGenerator.kt`, `PoTokenWebView.kt` and `JavaScriptUtil.kt` from `app/n_zik/android/core/youtube/security/potoken/` to a sandboxed Electron BrowserWindow. It retains the original HTML, attestation endpoints, token binding/order, expiry margin and bounded generation. Android WebView/UI dispatch and OkHttp are replaced by Electron and Node fetch; sensitive debug logging is omitted.

`engine/src/desktopMain/kotlin/Main.kt` adapts `InnerTubeXPlayer.kt`: same InnerTubeX v0.6.0 extractor, cipher service, remote player-config source, embedded-config fallback and audio transport capabilities. The original library's commonMain/desktopMain source sets are compiled unchanged from `vendor/innertubex-0.6.0`. Host IPC replaces Android application integration.

InnerTubeX release archive SHA-256: `bbdc215121c072f24421e171746a39dbdc3e08945649b5d4062fe468df87ca65`. Annotated v0.6.0 tag object: `2a0b8d7aa80f2d8da52e8003093ed12817bc0b2d`. All vendored files were compared byte-for-byte with the release archive. On 28 December 2026 the files that the desktop engine does not compile (other platforms, tests, build files) were removed; the rest is unchanged.
