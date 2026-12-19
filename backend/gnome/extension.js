import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import GObject from 'gi://GObject';
import Pango from 'gi://Pango';
import St from 'gi://St';

import { Extension } from 'resource:///org/gnome/shell/extensions/extension.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as PanelMenu from 'resource:///org/gnome/shell/ui/panelMenu.js';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';

Gio._promisify(Gio.SocketClient.prototype, 'connect_async');
Gio._promisify(Gio.DataInputStream.prototype, 'read_line_async');

const SOCKET = 'nas-sync-client.sock';

/** Time for a client that has just created its socket to listen on it. */
const LISTEN_MS = 500;

const COLUMN_SPACING = 18;
const ROW_SPACING = 8;
const MUTED_OPACITY = 190;

/** An item that holds other controls and does nothing by itself. */
const STILL = { activate: false, hover: false, can_focus: false };

function label(text, styleClass = '') {
  const actor = new St.Label({
    text,
    style_class: styleClass,
    y_align: Clutter.ActorAlign.CENTER,
  });
  actor.clutter_text.ellipsize = Pango.EllipsizeMode.MIDDLE;
  return actor;
}

function muted(text, styleClass = '') {
  const actor = label(text, `nas_sync_muted ${styleClass}`);
  actor.opacity = MUTED_OPACITY;
  return actor;
}

const Indicator = GObject.registerClass(
  class NasSyncIndicator extends PanelMenu.Button {
    _init(icons, send) {
      super._init(0.5, 'NAS Sync');
      this._icons = icons;
      this._send = send;

      this._icon = new St.Icon({ style_class: 'system-status-icon' });
      this.add_child(this._icon);

      this._status = muted('');
      const titles = new St.Widget({
        layout_manager: new Clutter.BoxLayout({ orientation: Clutter.Orientation.VERTICAL }),
        x_expand: true,
        y_align: Clutter.ActorAlign.CENTER,
      });
      titles.add_child(label('NAS Sync', 'nas_sync_title'));
      titles.add_child(this._status);

      this._more = new St.Button({
        style_class: 'button nas_sync_more',
        can_focus: true,
        child: new St.Icon({ icon_name: 'view-more-symbolic', icon_size: 16 }),
      });
      const header = new PopupMenu.PopupBaseMenuItem(STILL);
      header.add_style_class_name('nas_sync_header');
      header.add_child(titles);
      header.add_child(this._more);
      this.menu.addMenuItem(header);
      this.menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());

      this._table = new St.Widget({
        layout_manager: new Clutter.GridLayout({
          column_spacing: COLUMN_SPACING,
          row_spacing: ROW_SPACING,
        }),
        x_expand: true,
      });
      const body = new PopupMenu.PopupBaseMenuItem(STILL);
      body.add_child(this._table);
      this.menu.addMenuItem(body);

      this._commands = new PopupMenu.PopupMenu(this._more, 0.5, St.Side.TOP);
      this._commands.actor.hide();
      Main.uiGroup.add_child(this._commands.actor);
      this._manager = new PopupMenu.PopupMenuManager(this._more);
      this._manager.addMenu(this._commands);
      this._more.connect('clicked', () => this._commands.toggle());
      this.menu.connect('open-state-changed', (_menu, open) => {
        if (!open) {
          this._commands.close();
        }
      });
    }

    update(view) {
      this._icon.gicon = Gio.icon_new_for_string(`${this._icons}/${view.icon}.png`);
      this._status.text = view.status;
      this._more.accessible_name = view.labels.menu;
      this._showCommands(view.commands);
      this._showEntries(view);
    }

    _showCommands(commands) {
      this._commands.removeAll();
      for (const { command, label: text, enabled } of commands) {
        const item = this._commands.addAction(text, () => {
          this.menu.close();
          this._send(command);
        });
        item.setSensitive(enabled);
      }
    }

    _showEntries({ labels, entries, locale }) {
      this._table.destroy_all_children();
      const grid = this._table.layout_manager;
      if (!entries.length) {
        grid.attach(muted(labels.empty), 0, 0, 1, 1);
        return;
      }
      const date = new Intl.DateTimeFormat(locale, { dateStyle: 'short', timeStyle: 'short' });
      [labels.file, labels.folder, labels.action, labels.time].forEach((text, column) => {
        grid.attach(muted(text, 'nas_sync_heading'), column, 0, 1, 1);
      });
      entries.forEach((entry, index) => {
        const time = new Date(entry.time);
        const moment = Number.isNaN(time.getTime()) ? '' : date.format(time);
        [
          label(entry.file, 'nas_sync_file'),
          muted(entry.folder, 'nas_sync_folder'),
          muted(entry.action),
          muted(moment),
        ].forEach((cell, column) => grid.attach(cell, column, index + 1, 1, 1));
      });
    }

    _onDestroy() {
      this._commands.destroy();
      super._onDestroy();
    }
  },
);

/** The icon is in the bar only while the client runs and answers on its socket. */
export default class NasSyncExtension extends Extension {
  enable() {
    this._cancellable = new Gio.Cancellable();
    const path = GLib.build_filenamev([GLib.get_user_runtime_dir(), SOCKET]);
    this._address = Gio.UnixSocketAddress.new(path);
    this._monitor = Gio.File.new_for_path(path).monitor_file(Gio.FileMonitorFlags.NONE, null);
    this._monitor.connect('changed', (_monitor, _file, _other, event) => {
      if (event === Gio.FileMonitorEvent.CREATED) {
        this._connectLater();
      }
    });
    this._follow(this._cancellable);
  }

  disable() {
    this._cancellable.cancel();
    this._cancellable = null;
    this._monitor.cancel();
    this._monitor = null;
    this._address = null;
    if (this._timer) {
      GLib.source_remove(this._timer);
      this._timer = null;
    }
    this._disconnected();
  }

  _connectLater() {
    if (this._timer) {
      return;
    }
    this._timer = GLib.timeout_add(GLib.PRIORITY_DEFAULT, LISTEN_MS, () => {
      this._timer = null;
      this._follow(this._cancellable);
      return GLib.SOURCE_REMOVE;
    });
  }

  _disconnected() {
    this._connection?.close_async(GLib.PRIORITY_DEFAULT, null, null);
    this._connection = null;
    this._indicator?.destroy();
    this._indicator = null;
  }

  async _follow(cancellable) {
    if (this._connection) {
      return;
    }
    let connection = null;
    try {
      connection = await new Gio.SocketClient().connect_async(this._address, cancellable);
      if (cancellable.is_cancelled() || this._connection) {
        connection.close_async(GLib.PRIORITY_DEFAULT, null, null);
        return;
      }
      this._connection = connection;
      const lines = new Gio.DataInputStream({ base_stream: connection.get_input_stream() });
      for (;;) {
        const [line] = await lines.read_line_async(GLib.PRIORITY_DEFAULT, cancellable);
        if (line === null) {
          break;
        }
        this._show(JSON.parse(new TextDecoder().decode(line)));
      }
    } catch (error) {
      const expected =
        error instanceof Gio.IOErrorEnum || (error instanceof GLib.Error && !connection);
      if (!expected) {
        console.error('NAS Sync:', error);
      }
    }
    if (connection && connection === this._connection) {
      this._disconnected();
    }
  }

  _show(view) {
    if (!this._indicator) {
      this._indicator = new Indicator(`${this.path}/icons`, (command) => this._send(command));
      Main.panel.addToStatusArea(this.uuid, this._indicator);
    }
    this._indicator.update(view);
  }

  _send(command) {
    const bytes = new TextEncoder().encode(`${command}\n`);
    this._connection
      ?.get_output_stream()
      .write_bytes_async(new GLib.Bytes(bytes), GLib.PRIORITY_DEFAULT, null, null);
  }
}
