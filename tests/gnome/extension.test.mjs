import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { createServer } from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';

const UUID = 'nas-sync@nasos.com';
const DRIVER = 'nas-sync-test@nasos.com';
const kept = process.env.NAS_SYNC_TEST_OUTPUT;

const view = (paused) => ({
  locale: 'it',
  icon: paused ? 'paused' : 'synced',
  status: paused ? 'Sospesa' : 'Sincronizzato',
  labels: {
    menu: 'Menu',
    file: 'File',
    folder: 'Sincronizzazione',
    action: 'Operazione',
    time: 'Data',
    empty: 'Nessun file aggiornato',
  },
  commands: [
    { command: 'open', label: 'Apri', enabled: true },
    {
      command: paused ? 'resume' : 'pause',
      label: paused ? 'Riprendi' : 'Sospendi',
      enabled: true,
    },
    { command: 'quit', label: 'Esci', enabled: true },
  ],
  entries: [
    {
      file: 'Schermata del 2026-12-19 alle 00.43.41.png',
      folder: 'test-new',
      action: 'Aggiunto',
      time: '2026-12-19T00:44:06+01:00',
    },
    { file: 'a.txt', folder: 'test-new', action: 'Modificato', time: 'unknown' },
  ],
});

/** A client that quits when asked to, and starts again after a second. */
function client(path, received) {
  const server = createServer((socket) => {
    const show = (paused) => socket.write(`${JSON.stringify(view(paused))}\n`);
    show(false);
    socket.on('error', () => undefined);
    socket.on('data', (data) => {
      const command = data.toString().trim();
      received.push(command);
      if (command === 'pause') {
        show(true);
      } else if (command === 'quit') {
        socket.destroy();
        server.close(() => setTimeout(() => server.listen(path), 1000));
      }
    });
  });
  server.listen(path);
  return server;
}

/** Runs a shell without a screen, with folders, settings and bus of its own. */
function shell(home, runtime, output) {
  const environment = {
    PATH: process.env.PATH,
    LANG: 'C.UTF-8',
    HOME: home,
    XDG_RUNTIME_DIR: runtime,
    XDG_DATA_HOME: join(home, 'data'),
    XDG_CONFIG_HOME: join(home, 'config'),
    XDG_CACHE_HOME: join(home, 'cache'),
    NAS_SYNC_TEST_OUTPUT: output,
  };
  const start = `gsettings set org.gnome.shell enabled-extensions "['${UUID}', '${DRIVER}']"
    gsettings set org.gnome.shell welcome-dialog-last-shown-version 999
    exec timeout 60 gnome-shell --headless --no-x11 --virtual-monitor 1280x800`;
  const child = spawn('dbus-run-session', ['--', 'sh', '-c', start], { env: environment });
  let log = '';
  child.stderr.on('data', (data) => (log += data));
  child.stdout.on('data', (data) => (log += data));
  return new Promise((resolve) => child.on('close', () => resolve(log)));
}

test('the extension shows the state of the client and sends its commands', async () => {
  const home = mkdtempSync(join(tmpdir(), 'nas-sync-gnome-'));
  const runtime = join(home, 'run');
  const output = kept ?? home;
  const extensions = join(home, 'data/gnome-shell/extensions');
  mkdirSync(runtime, { mode: 0o700 });
  cpSync('backend/gnome', join(extensions, UUID), { recursive: true });
  cpSync('backend/icons/tray', join(extensions, UUID, 'icons'), { recursive: true });
  cpSync('tests/gnome/driver', join(extensions, DRIVER), { recursive: true });
  const received = [];
  const server = client(join(runtime, 'nas-sync-client.sock'), received);
  try {
    const log = await shell(home, runtime, output);
    const file = join(output, 'result.json');
    assert.ok(existsSync(file), log);
    const result = JSON.parse(readFileSync(file, 'utf8'));
    assert.equal(result.error, undefined, log);
    assert.ok(result.opened && result.commandsOpened && result.menuStaysOpen);
    assert.ok(result.commandsClosed);
    assert.deepEqual(result.afterPause, { menu: false, commands: false });
    assert.deepEqual(result.commands, ['Apri', 'Sospendi', 'Esci']);
    assert.ok(result.texts.includes('Sincronizzato'));
    assert.ok(result.texts.includes('Aggiunto'));
    assert.deepEqual(received, ['pause', 'quit']);
    const errors = log.split('\n').filter((line) => /nas-sync@|NAS Sync/.test(line));
    assert.deepEqual(errors, [], log);
  } finally {
    server.close();
    rmSync(home, { recursive: true, force: true });
  }
});
