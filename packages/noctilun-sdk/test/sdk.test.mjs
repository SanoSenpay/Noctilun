import test from 'node:test';
import assert from 'node:assert/strict';
import { createMockNoc, defineManifest } from '../dist/index.js';

test('defineManifest and Create.SettingMenu mock roundtrip', async () => {
  const manifest = defineManifest({
    manifest_version: 2,
    id: 'com.example.sdktest',
    name: 'SDK Test Plugin',
    version: '1.0.0',
    description: 'Unit test plugin',
    author: 'QA',
    api_version: '2.0',
    min_app_version: '0.1.0',
    entry: 'index.js',
    permissions: {
      required: ['storage', 'ui.settings', 'ui.theme'],
      network: ['https://api.example.com/*'],
    },
  });
  assert.equal(manifest.manifest_version, 2);

  const env = createMockNoc({
    grantedPermissions: ['storage', 'ui.settings', 'ui.theme', 'ui.custom_page', 'ui.overlay'],
    fetchMock: () => ({ status: 200, body: JSON.stringify({ ok: true }) }),
  });

  const menu = env.Create.SettingMenu({ title: 'Mock Menu' });
  const input = env.Create.SettingsTextInput({ id: 'apiKey', label: 'Key', defaultValue: 'abc' });
  menu.addTab({ id: 'main', label: 'Main' }).add(input);
  env.noc.ui.registerSettingsMenu(menu);

  const schema = JSON.parse(menu.commit());
  assert.equal(schema.mode, 'live');
  assert.equal(schema.root.tabs[0].children[0].value, 'abc');

  env.Create.Theme({ '--color-accent': '#8b5cf6' });
  assert.equal(env.inspectState().activeTheme['--color-accent'], '#8b5cf6');

  const resp = env.noc.net.fetch('https://api.example.com/status');
  assert.equal(resp.json().ok, true);
});
