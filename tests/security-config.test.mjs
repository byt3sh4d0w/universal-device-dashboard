import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';

const config = JSON.parse(readFileSync(new URL('../src-tauri/tauri.conf.json', import.meta.url)));
const capability = JSON.parse(readFileSync(new URL('../src-tauri/capabilities/local-dashboard.json', import.meta.url)));

test('only the main local window receives dashboard commands', () => {
  assert.deepEqual(config.app.security.capabilities, ['local-dashboard']);
  assert.deepEqual(capability.windows, ['main']);
  assert.equal(capability.local, true);
  assert.equal(capability.remote, undefined);
  assert.deepEqual(capability.permissions.toSorted(), [
    'allow-black-box-bookmark', 'allow-black-box-configure', 'allow-black-box-diagnose', 'allow-black-box-read', 'allow-black-box-sessions', 'allow-black-box-status',
    'allow-capture-system-change', 'allow-compare-system-changes', 'allow-control-service', 'allow-create-remote-invitation',
    'allow-execute-process-action', 'allow-get-process-icons', 'allow-get-process-pss', 'allow-get-snapshot', 'allow-get-snapshot-if-newer',
    'allow-list-devices', 'allow-list-inventory', 'allow-list-startup-entries', 'allow-list-system-changes',
    'allow-open-process-location', 'allow-remote-sharing', 'allow-request-process-end',
    'allow-revoke-remote-viewer', 'allow-set-performance-mode', 'allow-set-refresh-interval',
    'allow-set-startup-enabled', 'allow-start-remote-sharing', 'allow-stop-remote-sharing',
  ]);
});

test('production CSP excludes external connections and script evaluation', () => {
  const directives = new Map(config.app.security.csp.split(';').map(part => {
    const [name, ...values] = part.trim().split(/\s+/);
    return [name, values];
  }));
  assert.deepEqual(directives.get('connect-src'), ['ipc:', 'http://ipc.localhost']);
  assert.deepEqual(directives.get('script-src'), ["'self'"]);
  assert.deepEqual(directives.get('object-src'), ["'none'"]);
  assert.deepEqual(directives.get('frame-src'), ["'none'"]);
});

test('development server is loopback and production uses bundled assets', () => {
  assert.equal(new URL(config.build.devUrl).hostname, '127.0.0.1');
  assert.equal(config.build.frontendDist, '../dist');
  assert.equal(config.app.windows.length, 1);
});
