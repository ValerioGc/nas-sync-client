import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Shell from 'gi://Shell';
import St from 'gi://St';

import { Extension } from 'resource:///org/gnome/shell/extensions/extension.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

const UUID = 'nas-sync@nasos.com';
const OUTPUT = GLib.getenv('NAS_SYNC_TEST_OUTPUT');

Gio._promisify(Shell.Screenshot.prototype, 'screenshot');

const wait = (ms) =>
  new Promise((resolve) => {
    GLib.timeout_add(GLib.PRIORITY_DEFAULT, ms, () => {
      resolve();
      return GLib.SOURCE_REMOVE;
    });
  });

async function until(what, read) {
  for (let turn = 0; turn < 100; turn += 1) {
    const value = read();
    if (value) {
      return value;
    }
    await wait(100);
  }
  throw new Error(`${what} did not happen`);
}

const indicator = () => Main.panel.statusArea[UUID];

function texts(actor) {
  const own = actor instanceof St.Label ? [actor.text] : [];
  return [...own, ...actor.get_children().flatMap(texts)];
}

async function screenshot(name) {
  const file = Gio.File.new_for_path(`${OUTPUT}/${name}.png`);
  const stream = file.replace(null, false, Gio.FileCreateFlags.NONE, null);
  await new Shell.Screenshot().screenshot(false, stream);
  stream.close(null);
}

async function click(pointer, actor) {
  const [x, y] = actor.get_transformed_position();
  const [width, height] = actor.get_transformed_size();
  const now = () => GLib.get_monotonic_time();
  pointer.notify_absolute_motion(now(), x + width / 2, y + height / 2);
  await wait(100);
  pointer.notify_button(now(), Clutter.BUTTON_PRIMARY, Clutter.ButtonState.PRESSED);
  await wait(50);
  pointer.notify_button(now(), Clutter.BUTTON_PRIMARY, Clutter.ButtonState.RELEASED);
  await wait(500);
}

async function choose(pointer, command) {
  const { menu, _more: more, _commands: commands } = indicator();
  if (!menu.isOpen) {
    await click(pointer, indicator());
  }
  await click(pointer, more);
  const item = commands._getMenuItems().find((entry) => entry.label.text === command);
  await click(pointer, item);
  return { menu: menu.isOpen, commands: commands.isOpen };
}

async function drive() {
  const result = { state: Main.extensionManager.lookup(UUID)?.state };
  const seat = Clutter.get_default_backend().get_default_seat();
  const pointer = seat.create_virtual_device(Clutter.InputDeviceType.POINTER_DEVICE);
  await until('The icon', indicator);
  await until('The start of the shell', () => !Main.layoutManager._startingUp);
  Main.overview.hide();
  await until('The overview closing', () => !Main.overview.visible);

  await click(pointer, indicator());
  result.opened = indicator().menu.isOpen;
  result.texts = texts(indicator().menu.box);
  await screenshot('menu');
  await click(pointer, indicator()._more);
  result.commandsOpened = indicator()._commands.isOpen;
  result.menuStaysOpen = indicator().menu.isOpen;
  result.commands = texts(indicator()._commands.box);
  await screenshot('commands');
  await click(pointer, indicator()._more);
  result.commandsClosed = !indicator()._commands.isOpen;

  result.afterPause = await choose(pointer, 'Sospendi');
  await until('The new state', () => indicator()._status.text === 'Sospesa');
  await choose(pointer, 'Esci');
  await until('The icon leaving', () => !indicator());
  await until('The icon coming back', indicator);
  Main.extensionManager.disableExtension(UUID);
  await until('The disabling', () => !indicator());
  Main.extensionManager.enableExtension(UUID);
  await until('The icon after a new enabling', indicator);
  return result;
}

export default class NasSyncTestDriver extends Extension {
  enable() {
    drive()
      .catch((error) => ({ error: `${error}\n${error.stack}` }))
      .then((result) => {
        GLib.file_set_contents(`${OUTPUT}/result.json`, JSON.stringify(result));
        global.context.terminate();
      });
  }

  disable() {}
}
