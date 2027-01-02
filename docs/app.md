# The desktop app

`app/` holds devsetup as a desktop app: a window built with React in `app/src`, on a Rust backend in `app/src-tauri` that uses the `devsetup` library. The backend owns the plan, the options and the run. The window only shows them and keeps what you are looking at.

Run the commands on this page from `app/`. You need [pnpm](https://pnpm.io) and Tauri's [prerequisites](https://v2.tauri.app/start/prerequisites/). `devsetup --only node,rust,tauri` installs all of them on Linux; on Windows add `build`. On Linux, a machine that only runs the app needs the appindicator library: `libayatana-appindicator3-1` on Ubuntu and Debian, `libayatana-appindicator` on Arch.

## The tray icon and background checks

The app keeps running in the tray when you close its window with X. Only one instance runs: starting it again brings its window forward. To end it, right-click the icon and choose **Quit**, which asks first during a run or while something runs in the terminal. `Q` in the window also ends it.

- **Click the icon** to see every tool with its version, the updates on top, and the time of the last check. On Windows this is a small window. Linux doesn't report clicks on the icon, so there the menu has the same list.
- **Update** opens the window and updates the selected steps that have an update. This is a real run, even if **Dry run** is on, and it doesn't change what you selected.
- **The dot** on the icon means that a selected step has an update.

A background check is the same check as the button in the window. It runs when the app starts and then every 24 hours, but never during another check or a run; then it follows afterwards. You only get a notification for an update that you haven't been told about yet.

Under **Run settings > App** you can change the interval to 6 hours, 12 hours, daily or weekly, or switch the checks off. **Start at sign-in** is off by default and starts the app hidden in the tray, like `devsetup-app --hidden`.

Some Linux desktops have no tray, such as GNOME without an extension. There, X quits the app as usual, and a hidden start opens the window after 30 seconds.

The app keeps the interval in `~/.config/devsetup/app.json`, and what the last check found in `last-check.json` next to it. Delete them to start over.

## The terminal

The terminal opens at the bottom of the window. There is one at a time. Starting another one or closing it asks first while something still runs in it. Windows doesn't tell whether a shell is waiting for a command, so there an open shell always counts.

- **Run in terminal** runs the plan with the `devsetup` command, where you can answer what a step asks. It uses the command next to the app, which the installer puts there, or else the one on your `PATH`. Meanwhile the app starts no check or run of its own. Afterwards the last check counts as out of date, because the app doesn't see what the steps did.
- **New shell** opens PowerShell on Windows and your login shell on Linux. It finds the tools that a run just installed.

`Ctrl+Shift+C` copies what you selected and `Ctrl+Shift+V` pastes, because `Ctrl+C` belongs to the program. While the terminal has the keyboard, the shortcuts of the app don't work; click next to it to get them back.

## Develop

```sh
pnpm install
pnpm tauri dev
```

Quit an installed devsetup in the tray first, or this only brings its window forward. **Run in terminal** uses the command from `cargo build` if there is one, so build it again after a change.

The app checks your tools as soon as it opens. That is a dry run and changes nothing, but the **Run** button is real, also in development. Switch on **Dry run** before you try it.

Some screens only appear during a real installation: failures, the password for sudo, the restart after WSL. `pnpm dev` shows them in a browser with made-up data:

```text
http://localhost:1420/?mock=<scene>
```

The scenes are `plan`, `resumed`, `stale`, `checkFailed`, `running`, `failures`, `cancelled`, `done`, `broken`, `restart`, `password`, `close`, `popup` and `unsupported`, from `app/src/dev`. A build leaves them out.

Check a change with:

```sh
pnpm typecheck
pnpm lint
pnpm test
cargo clippy -p devsetup-app --all-targets -- -D warnings
cargo test -p devsetup-app
```

clippy and the tests need the folder `app/dist`, which `pnpm build` writes. Without `-p`, cargo only builds the command line tool, so `cargo install --path .` in the repo's root works without any of this.

## Build the installer

```sh
pnpm bundle
```

This builds the `devsetup` command first and ships it with the app, so that both have the same version. That part is in `src-tauri/tauri.bundle.conf.json`, which only this command uses. `pnpm tauri build` builds the app without the command.

It writes the installer to `target/release/bundle/nsis/devsetup_<version>_x64-setup.exe` and the program to `target/release/devsetup-app.exe`. The version is the one in the root `Cargo.toml`. The installer isn't signed, so SmartScreen may ask before it runs. It installs for your user only and needs no administrator rights.

On Linux the build only writes the programs, `target/release/devsetup-app` and `target/release/devsetup`.

## Pin it to the taskbar

Install it, open **devsetup** from the Start menu, right-click its icon in the taskbar and choose **Pin to taskbar**.

## Change the icon

The source is `app/public/icon.svg`, which the window also shows in its header. After a change, render the other sizes:

```sh
pnpm tauri icon public/icon.svg
```

Then delete what the bundle doesn't use from `app/src-tauri/icons`: the folders `android` and `ios`, `Square*Logo.png`, `StoreLogo.png`, `64x64.png` and `icon.png`. Look at the result at 16 pixels, on a light and a dark background, since that is the size in the title bar.
