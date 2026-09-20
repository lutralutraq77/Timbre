const feed = require('./update-feed.json');
module.exports = {
  appId: 'io.github.lutralutraq77.musical', productName: 'Timbre',
  // External Java and metadata processes need real files, not paths in ASAR.
  asar: false,
  files: ['src/**', 'test/timbre-smoke.cjs', 'test/android-settings-preload.cjs', 'assets/**', 'package.json', 'update-feed.json', 'LICENSE', 'vendor/n-zik-playback/**'],
  extraResources: [
    { from: '.runtime/java', to: 'app/.runtime/java' },
    { from: '.runtime/tools', to: 'app/.runtime/tools', filter: ['yt-dlp'] },
    { from: 'engine/build/install/lib', to: 'app/engine/build/install/lib' },
    { from: 'vendor/innertubex-0.6.0/LICENSE', to: 'app/INNERTUBEX-LICENSE' }
  ],
  linux: { target: ['AppImage'], category: 'AudioVideo', syncDesktopName: true, icon: 'assets/icon.png', executableName: 'timbre',
    artifactName: 'Timbre-${version}-${arch}.${ext}' },
  publish: [{ provider: 'github', ...feed, releaseType: 'release' }],
};
