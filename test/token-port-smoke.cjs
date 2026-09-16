const { app } = require('electron');
const path = require('node:path');
const assert = require('node:assert/strict');
const { NzikTokens } = require('../src/nzik-tokens.cjs');
const root = path.resolve(__dirname, '..');
app.setPath('userData', path.join(root, 'test-output/token-port-profile'));
app.whenReady().then(async () => {
  const tokens = new NzikTokens(root);
  try {
    const result = await tokens.get('dQw4w9WgXcQ', 'Musical-test-session');
    assert.ok(result?.playerRequestToken && result?.streamingDataToken, 'N-Zik token port must mint both session and video tokens');
    assert.notEqual(result.playerRequestToken, result.streamingDataToken);
    console.log('PASS: original N-Zik HTML mints session and video tokens in sandboxed Electron');
    tokens.close(); app.exit(0);
  } catch (error) { console.error(error.message); tokens.close(); app.exit(1); }
});
