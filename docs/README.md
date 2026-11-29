# Heckler

A tiny cross-platform tray app that sends you sarcastic notifications.
*"You suck at programming."* Built with Tauri v2, Rust and Svelte.

> Status: in development. See `docs/TASKS.md` for progress.

## Features (planned v1)

- Random-interval native notifications with a curated bank of roasts
- Categories (dev, finance, motivation, wellness) and spiciness levels
- Pause, snooze, quiet hours, autostart
- 100% offline, no telemetry

## Development

Prerequisites: Node 20+, pnpm, Rust stable, and the
[Tauri v2 system dependencies](https://v2.tauri.app/start/prerequisites/).

```bash
pnpm install
pnpm tauri dev
```

Linux note: the tray needs `libayatana-appindicator3`. On GNOME, install the
"AppIndicator and KStatusNotifierItem Support" extension to see the tray icon.

## Docs

- `AGENTS.md`: instructions for AI coding agents
- `docs/PRD.md`: product requirements
- `docs/ARCHITECTURE.md`: technical design and IPC contract
- `docs/MESSAGES.md`: message bank format and content rules
- `docs/TASKS.md`: ordered backlog

## Vibe-coding kickoff prompt

Paste this into your agent (Claude Code, Cursor, Codex...) to start:

```
Read AGENTS.md, docs/PRD.md and docs/ARCHITECTURE.md.
Then execute docs/TASKS.md starting at the first unchecked task (T0.1).
Work one task at a time, run the Definition of Done commands after each,
tick the box, and commit with a Conventional Commit message.
Stop and ask me before adding dependencies not listed in the tasks.
```

## License

TBD
