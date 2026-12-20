# Development guide

This guide describes the implementation of NAS Sync. The [README](README.md) describes the user workflow. The [NAS integration
guide](NAS-INTEGRATION.md) covers the NAS side.

## Technology and project boundaries

Vue 3, TypeScript, Vite and SCSS in the frontend; Rust and Tauri 2 in the backend. The project
started as a copy of NAS Finder and keeps its tooling, scripts, lint and style rules. It does not
import code from the NAS projects.

Dependencies beyond NAS Finder include the Tauri `tray-icon` and `image-png` features, the official
plugins `dialog`, `single-instance`, `autostart` and `notification` (used from Rust only),
`reqwest` with rustls, `rustls` and `ring` (already in its tree), `tokio`, and `keyring` (the
Credential Manager on Windows, the Secret Service on Linux). The frontend adds no package.

## Repository layout

| Path                                   | Responsibility                                                        |
| -------------------------------------- | --------------------------------------------------------------------- |
| `src/App.vue`                          | Main window with setup, state, syncs, history, and dialogs.           |
| `src/components/MiniView.vue`          | Summary window of the tray (`index.html#mini`).                       |
| `src/components/ConnectWizard.vue`     | Address, fingerprint and account steps.                               |
| `src/components/`                      | Syncs, rule dialog, NAS folder browser, history, options and common.  |
| `src/composables/useClient.ts`         | State of a window, read at each `client-state` event (30 s fallback). |
| `src/services/client.ts`               | Typed wrappers of the native commands.                                |
| `src/i18n/`                            | English and Italian interface messages.                               |
| `backend/src/i18n/`                    | English and Italian tray labels and notification messages.            |
| `backend/src/client.rs`                | Link, syncs, reconciliation of the engine and overall state.          |
| `backend/src/nas.rs`, `tls.rs`         | Gateway exchanges and trust in the NAS authority.                     |
| `backend/src/engine.rs`                | Syncthing as a supervised child process and its API.                  |
| `backend/src/tray.rs`, `notices.rs`    | Tray icon, menu, summary placement and notifications.                 |
| `backend/src/panel.rs`, `gnome.rs`     | Socket of the GNOME extension and its installation, on Linux only.    |
| `backend/gnome/`                       | The GNOME extension, included in the binary.                          |
| `backend/src/emblem.rs`                | Badge on the icon of the folders in sync, on Linux only.              |
| `backend/src/settings.rs`, `secret.rs` | `client.json` and the private key in the protected storage.           |
| `backend/src/check.rs`, `log.rs`       | Step-by-step check of the link, name lookup, and `client.log`.        |
| `backend/src/discovery.rs`             | The discovery of NAS Finder, without a saved list.                    |
| `scripts/build/engine.mjs`             | Download and SHA-256 check of the official Syncthing release.         |

## Native command API

| Command                                            | Behavior                                                             |
| -------------------------------------------------- | -------------------------------------------------------------------- |
| `get_state`, `get_history`                         | The snapshot of the client and the newest history entries.           |
| `discover_nas`                                     | NAS Finder discovery on the local network.                           |
| `probe_nas`                                        | Reaches the gateway and returns the authority fingerprint.           |
| `connect_nas`                                      | Certificate issue, pairing and link, with the confirmed fingerprint. |
| `move_nas`, `disconnect_nas`                       | New address of the same authority; unpairing.                        |
| `check_connection`                                 | Address, gateway, pairing, engine, sync port and link, one by one.   |
| `nas_folders`, `pick_folder`                       | Folders of the NAS disks; folder dialog of the system.               |
| `create_sync`, `update_sync`, `remove_sync`        | Syncs of this computer, through the NAS.                             |
| `open_sync_folder`                                 | Opens the computer folder of a sync, named by its identity.          |
| `set_paused`, `save_preferences`, `set_appearance` | Pause of every sync, options, language and theme.                    |
| `panel_state`                                      | Whether the GNOME extension can be used and is connected.            |
| `update_state`                                     | The installed version and whether the client can update itself.      |
| `open_main`, `hide_mini`, `quit_app`               | Windows and exit, from the summary.                                  |
| `window_rounded`                                   | Whether the interface draws rounded corners on the window.           |

The main window may call every command but `hide_mini`; the summary only the state, the history,
the pause and the window commands (`backend/capabilities/`). Errors cross IPC as codes the
frontend translates.

## Localization and dependencies

Keep user-facing translations in `src/i18n/lang/` and `backend/src/i18n/`.
Hardcoded diagnostics, source comments, test descriptions and project documentation use English.
Tests may assert Italian output when checking the Italian translations.

Development dependencies include tools loaded indirectly by the build and test configurations.
`jiti` loads the TypeScript ESLint configuration, `vue-eslint-parser` is a required peer of
`eslint-plugin-vue`, `sass` compiles component styles, and `@vitest/coverage-v8` supplies the
coverage provider. Their absence from application imports does not make them unused.
The Tauri CLI, Allure CLI and `npm-run-all2` are used by package scripts.
Keep both `package-lock.json` and `pnpm-lock.yaml`. CI installs with npm, while local development
also supports pnpm. `npm run lint:lock` checks the npm manifest and lockfile.

## Trust and secrets

The first link accepts the certificate of the gateway only to download `/auth/ca.crt`, checks
that the certificate of the gateway comes from that authority and shows its SHA-256. Every later
link trusts that authority only, whatever name the NAS is reached at. The certificate and the
authority are in `client.json`; the private key is in the protected storage of the system and
never in the files of the client. The account password is used for sign-in and confirmation only,
then dropped.

`secret.rs` stores the key on a single line. A GNOME keyring without a password, usual with the
automatic login, is a text file with one value per line. A value on several lines makes that file
unreadable at the next start of the keyring, with the secrets of every other application. When the
keyring does not answer, the client says so and can still be disconnected from the NAS.

## Engine

`engine.rs` runs the bundled Syncthing with `--home` in the data folder of the application, an API
on `127.0.0.1` at a port chosen at each start, the key in `STGUIAPIKEY` and `STMONITORED=1` (one
process, restarted by the client). The first `config.xml` disables global and local
discovery, relays, NAT traversal, usage and crash reports, and automatic upgrades. The listener
binds only to loopback. The NAS is reached at its address; folders are `sendonly`, `receiveonly` or
`sendreceive`, the opposite of the NAS. The client gives the engine its configuration at each
start and after every change, removing folders and devices nobody asks for.

An engine left running by an application that was killed (a crash, a reload of `tauri dev`) holds
the lock of its home, and a new one would stop at once with "Failed to acquire lock". The API port of
each responsive engine is kept in `api-port`. Before starting, the client asks that port to
shut down (`POST /rest/system/shutdown` with the same key). What the engine writes goes to
`engine.log` in its home, written again at each start. This log provides startup diagnostics when
the client reports that the engine is unavailable. The pairing waits up to 20 seconds for an engine still starting.
The long poll of the events waits 20 seconds, under the 30 of the HTTP client.

The client sends `client-state` to the windows after each reading of the state (every 5 seconds,
or at once after a change); a window reads the state then, and on its own every 30 seconds, and
asks for no history before a NAS is linked.

The engine is given only the syncs whose computer folder was chosen on this computer. The `chosen` map in
`client.json` associates each sync ID with its local folder, written when a sync is created or edited here. A sync
the NAS lists with another folder, or one this computer never chose, shows `unchosen` and stays out
of the engine until it is edited here; the list the NAS gives at the first start after the update is
taken as chosen. `forbidden()` refuses the top of a disk, the home folder whole, the folders of the
system and those of the application. Each folder keeps for 30 days in `.stversions` what the NAS
deleted or replaced (versioning `trashcan`).

The engine creates `.stfolder` in every synced folder, `.stignore` where there are exclusions and
`.stversions` with the first replaced file. The leading dot hides them on Linux, where a file manager
set to show hidden files still lists them, and on Windows the engine gives them the hidden attribute.
The names stay those of Syncthing, because a folder that loses its marker stops syncing.

The bundled engine is a static program and resolves names such as `nas.local` to the loopback. The
client resolves the host with the system resolver and gives the engine the resulting addresses, again
at each reading of the syncs, so a new address of the NAS is followed. The engine tries the NAS
every 10 seconds. `lastDialStatus` of the engine says why it failed, and the client reports
`sync_port_unreachable` when the gateway answers and the sync port does not. The NAS opens that port
only once a sync is active, so for the first 60 seconds without the link the state is `connecting`
and no problem is reported.

`client.log`, beside `client.json`, records the changes of state with the reason given by the
engine, the configuration given to it, the failed commands and each step of `check_connection`.
It restarts past 512 KiB and keeps the previous file as `client.log.old`.

The history follows `LocalChangeDetected`, `RemoteChangeDetected` and failed `ItemFinished`
events, at most 300 entries in `history.json`. A change of the computer is recorded when it is found
and stays marked as waiting until the engine reports that the NAS has the whole folder. The local
changes of a `nas-to-pc` sync are left out because they are never sent.

The engine reports every written file as `modified`. `known.rs` keeps in `files/`, beside
`client.json`, the hashes of the paths each folder already has, and an entry is `added` when its
path is not among them. A sync created here starts without files. For the syncs older than these
files, and after a gap in the events, the paths are read from the engine (`/rest/db/browse`). The
entries already in the history keep the action they were recorded with.

`opener.rs` opens a folder with `xdg-open` or `explorer`. An AppImage changes `LD_LIBRARY_PATH` and
other variables for its own libraries, and the program is started with those of the system.

## Badge of the folders in sync

`emblem.rs` sets `metadata::custom-icon` on each folder with `gio set`. GNOME keeps that attribute for
the user, outside the folder, so nothing more is synced. The icon is an SVG in `folder-icons`, in the
data folder of the application, made of the largest folder icon of the theme and the badge. The name of
the file comes from its content, because the file manager keeps an icon it has already read. The
emblems of GNOME Files are not used, since it draws them beside the icon.

The folders are marked at the start of the client and when their list changes, never while the NAS has
not answered. `marked.json`, beside `client.json`, lists them, so a folder that leaves the list gets its
icon back even after a restart. An icon that is not in `folder-icons` belongs to the user and is left as
it is. After each change the permissions of the folder are written again with the same value, because an
open window of GNOME Files reads the attributes only when the folder reports a change.

## Window corners

`titlebar.rs` creates the windows of `tauri.conf.json`, which have `create` off, so that only on Linux
they are transparent. `windowShape.ts` asks `window_rounded` at the start and after each change of
size, and sets `data-rounded` on the root element. `theme.scss` then draws a border and a radius of
`$window_radius` on `#app`. A window that is maximized or fills the screen keeps square corners, and
on Windows the system rounds them by itself.

## GNOME extension

`gnome.rs` writes the files of `backend/gnome/` in `~/.local/share/gnome-shell/extensions` and adds the
extension to `enabled-extensions` of `org.gnome.shell` with `gsettings`. A list it cannot read
exactly is never written back. At each start the files are brought to the version of the client,
and the shell loads them at the next login. An extension turned off in the settings of GNOME stays
off.

`topBar` in `client.json` is empty until the choice is made. While it is empty, each start on the
GNOME named by `TRIED` in `gnome.rs` runs `adopt_panel`, which turns the extension on and saves the
choice. A failure leaves it empty, so the next start tries again. On the other versions only the
option turns it on. If the shell has not connected a few seconds later, a notification names the next
login.

While the option is on, `panel.rs` listens on `nas-sync-client.sock` in the runtime folder of the
user. The client sends one line of JSON at each change, with every text already in its language. The
extension answers with `open`, `pause`, `resume` or `quit`. It keeps no settings, polls nothing, and
shows its icon only while it is connected. The start with the system passes `--minimized`, and the
window stays closed only if the preferences ask for it.

`npm run test:gnome` uses the extension with a real pointer in a GNOME Shell without a screen, with
folders, settings and bus of its own. It needs `gnome-shell` and `dbus-run-session`. With
`NAS_SYNC_TEST_OUTPUT` set to a folder it keeps the screenshots there. Only GNOME 48 was tried.

## Updates from the options

The tab **Updates** is drawn by `UpdateOptions.vue` from an `UpdateState` and covers the search, the
download, the restart and a failure. `update_state` gives the installed version and the status
`unavailable`, which keeps the button disabled. The update itself needs the Tauri updater plugin, a
signing key for the releases and the address of the published versions, none of which is present.

## Verification

```sh
npm run format:check
npm run lint
npm run type-check
npm run test:coverage
npm run test:e2e
npm run test:build
npm run release:test:unit
npm run test:gnome
cargo fmt --manifest-path backend/Cargo.toml --check
cargo clippy --manifest-path backend/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path backend/Cargo.toml
```

Frontend coverage requires at least 80% per file. The Rust tests use a local HTTPS server with
a test authority (`backend/tests/tls/fixtures`) and a simulated engine API. The optional real-engine check uses the bundled binary.

```sh
NAS_SYNC_ENGINE=backend/binaries/syncthing-x86_64-unknown-linux-gnu \
  cargo test --manifest-path backend/Cargo.toml -- --ignored real_engine
```

`-- --ignored real_keyring` writes and removes a test entry in the protected storage of the
session. On Linux the Secret Service is reached through libdbus (`libdbus-1-dev` to build).

## Release tooling

The release scripts, the audit and the build workflows are those of NAS Finder. The build
workflow downloads the engine of each platform through `npm run tauri -- build`, and installs
`libayatana-appindicator3-dev` for the tray on Linux.
