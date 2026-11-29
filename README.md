# Heckler

A tiny cross-platform tray app that sends you sarcastic notifications.
*"You suck at programming."* Built with Tauri v2, Rust, Svelte 5, and TypeScript.

> Status: in development. See [`docs/TASKS.md`](docs/TASKS.md) for progress.

## Features planned for v1

- Random-interval native notifications from a curated bank of roasts
- Categories (dev, finance, motivation, wellness) and intensity levels
- Pause, snooze, quiet hours, and autostart
- Fully offline; no telemetry

## Development

Prerequisites: Node.js 20+, pnpm, Rust stable, and the
[Tauri v2 system dependencies](https://v2.tauri.app/start/prerequisites/).

```bash
pnpm install
pnpm tauri dev
```

On Linux, the tray needs `libayatana-appindicator3`; notifications need a running
notification daemon. GNOME may require the AppIndicator extension to show tray icons.

## Project documents

- [`AGENTS.md`](AGENTS.md): instructions for AI coding agents
- [`docs/PRD.md`](docs/PRD.md): product requirements
- [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md): technical design and IPC contract
- [`docs/MESSAGES.md`](docs/MESSAGES.md): message bank format and content rules
- [`docs/TASKS.md`](docs/TASKS.md): ordered backlog

## License

TBD
