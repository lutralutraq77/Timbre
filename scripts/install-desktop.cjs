const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const root = path.resolve(__dirname, '..');
const applications = path.join(os.homedir(), '.local/share/applications');
const bin = path.join(os.homedir(), '.local/bin');
fs.mkdirSync(applications, { recursive: true }); fs.mkdirSync(bin, { recursive: true });
const launch = path.join(root, 'scripts/launch.sh');
fs.chmodSync(launch, 0o755); fs.chmodSync(path.join(root, 'scripts/setup.sh'), 0o755);
const quote = text => text.replace(/([\\"`$])/g, '\\$1').replace(/%/g, '%%');
fs.writeFileSync(path.join(applications, 'timbre.desktop'), `[Desktop Entry]\nType=Application\nName=Timbre\nComment=Search, play, and rediscover your music\nExec="${quote(launch)}"\nIcon=${root}/assets/icon.svg\nTerminal=false\nCategories=AudioVideo;Audio;Player;\nStartupWMClass=timbre\nKeywords=Music;Songs;YouTube;Player;\n`);
const command = path.join(bin, 'musical');
if (fs.existsSync(command) && fs.realpathSync(command) !== launch) throw new Error('A different musical command already exists; desktop entry installed, command left untouched.');
if (!fs.existsSync(command)) fs.symlinkSync(launch, command);
console.log(`Installed Timbre in your application menu. Command: ${command}`);

// Keep the old command working, but show only Timbre in the app menu.
const oldDesktop = path.join(applications, 'musical.desktop');
if (fs.existsSync(oldDesktop) && fs.readFileSync(oldDesktop,'utf8').includes(launch)) fs.unlinkSync(oldDesktop);
const timbreCommand = path.join(bin,'timbre');
if (!fs.existsSync(timbreCommand)) fs.symlinkSync(launch,timbreCommand);
