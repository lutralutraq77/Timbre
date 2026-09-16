// Run in a terminal: node scripts/connect-updates.cjs
// Input is hidden, credentials never appear in argv or logs.
const readline = require('node:readline');
const fs = require('node:fs/promises');
const os = require('node:os');
const path = require('node:path');
const feed = require('../update-feed.json');
async function main() {
  if (!process.stdin.isTTY) throw new Error('Run this command in a terminal.');
  console.log(`Connect private updates for ${feed.owner}/${feed.repo}.`);
  console.log('Use a fine-grained GitHub token with Contents: Read-only access to this repository.');
  const input = readline.createInterface({ input: process.stdin, output: process.stdout });
  let hidden = false;
  input._writeToOutput = text => { if (!hidden) process.stdout.write(text); };
  process.stdout.write('GitHub token (hidden): '); hidden = true;
  const token = await new Promise(resolve => input.question('', resolve));
  input.close(); process.stdout.write('\n');
  if (!/^[A-Za-z0-9_]{20,255}$/.test(token)) throw new Error('Token format is invalid; nothing saved.');
  const response = await fetch(`https://api.github.com/repos/${feed.owner}/${feed.repo}`, {
    headers: { Authorization: `Bearer ${token}`, Accept: 'application/vnd.github+json' }, signal: AbortSignal.timeout(15000)
  });
  if (!response.ok) throw new Error('GitHub could not confirm repository access; nothing saved.');
  const directory = path.join(process.env.XDG_CONFIG_HOME || path.join(os.homedir(), '.config'), 'Musical');
  await fs.mkdir(directory, { recursive: true });
  const destination = path.join(directory, 'github-update-token');
  const temporary = `${destination}.${process.pid}.tmp`;
  await fs.writeFile(temporary, token, { mode: 0o600, flag: 'wx' });
  await fs.rename(temporary, destination);
  console.log('Update access saved on this laptop. Reopen the installed Timbre app.');
}
main().catch(error => { console.error(error.message); process.exitCode = 1; });
