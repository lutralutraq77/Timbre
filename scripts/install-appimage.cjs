const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const root = path.resolve(__dirname, '..');
const version = require('../package.json').version;
const source = path.join(root, 'dist', `Timbre-${version}-x86_64.AppImage`);
const directory = path.join(os.homedir(), '.local', 'opt', 'musical');
const destination = path.join(directory, 'Musical.AppImage');
fs.mkdirSync(directory, { recursive: true });
if (fs.existsSync(destination)) fs.copyFileSync(destination, `${destination}.previous`);
fs.copyFileSync(source, `${destination}.new`);
fs.chmodSync(`${destination}.new`, 0o755);
fs.renameSync(`${destination}.new`, destination);
// The existing command and desktop shortcut continue through this launcher.
// Source launches remain available with npm start.
const launcher = path.join(root, 'scripts', 'launch.sh');
fs.writeFileSync(path.join(directory, 'source-location'), root + '\n', { mode: 0o600 });
require('./install-desktop.cjs');
console.log(`Installed self-updating Timbre: ${destination}`);
