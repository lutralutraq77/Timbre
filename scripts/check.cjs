const fs = require('node:fs');
const path = require('node:path');
const { execFileSync } = require('node:child_process');
for (const directory of ['src', 'scripts', 'test']) {
  for (const file of fs.readdirSync(path.join(__dirname, '..', directory))) {
    if (/\.(cjs|js)$/.test(file)) execFileSync(process.execPath, ['--check', path.join(__dirname, '..', directory, file)], { stdio: 'inherit' });
  }
}
console.log('All JavaScript syntax checks passed.');
