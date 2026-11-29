# Heckler

Heckler is a lightweight desktop tray app that sends occasional sarcastic
notifications. Configure the interval, choose roast categories and intensity, or
add your own messages. The app keeps running with its settings window closed.

![Heckler app icon](src-tauri/icons/icon.png)

## Install

Download a platform installer from the project's GitHub Releases page:

- **Windows:** `.msi` or `.exe` installer.
- **macOS:** `.dmg` installer. Builds are unsigned and not notarized, so macOS
  may ask you to confirm before opening the app.
- **Linux:** `.deb`, `.rpm`, or `.AppImage`, depending on the release.

On Linux, the tray requires `libayatana-appindicator3` and notifications require
a running desktop notification daemon. GNOME may need the AppIndicator extension
to show tray icons. AppImage may require FUSE.

## Features

- Random-interval native notifications, with category, intensity, and language filters.
- Pause, snooze, quiet hours, and launch-at-login controls.
- Add and remove custom messages.
- Settings window that hides when closed; quit from the tray menu.
- Fully offline: no accounts, telemetry, or network access.

## Screenshots

The app icon above is the current visual preview. Settings-window screenshots are not available yet.

## Development

Prerequisites: Node.js 20+, pnpm 10+, stable Rust, and the
[Tauri v2 system dependencies](https://v2.tauri.app/start/prerequisites/).

```bash
pnpm install
pnpm tauri dev
```

Build production installers with:

```bash
pnpm tauri build
```

Run the project checks with:

```bash
pnpm check
pnpm lint
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo clippy --manifest-path src-tauri/Cargo.toml -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

## Content and privacy

Messages are playful roasts about habits and behavior. Shipped messages must not
target protected characteristics, mock health conditions, encourage harm, or
insult a person's worth. See [`docs/MESSAGES.md`](docs/MESSAGES.md) for the full
content rules. Custom-message content is the user's responsibility.

Heckler stores settings and custom messages locally. It does not read user files or activity, and it sends no data over the network.

## Project documents

- [`docs/PRD.md`](docs/PRD.md): product requirements
- [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md): technical design and IPC contract
- [`docs/TASKS.md`](docs/TASKS.md): project backlog

## License

Heckler is distributed under the [MIT License](LICENSE).
