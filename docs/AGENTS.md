# AGENTS.md

Instructions for AI coding agents working on **Heckler**.
Read this file fully before touching code. Then read `docs/PRD.md` and `docs/ARCHITECTURE.md`.

## 1. What this project is

Heckler is a tiny cross-platform desktop app (Tauri v2) that lives in the system tray
and sends the user native notifications containing playful, sarcastic "troll" messages
("You suck at programming", "Get rich or die trying"...) at random intervals.

It is a **fun, lightweight, low-resource** app. Simplicity beats cleverness.

## 2. Stack (do not change without asking)

| Layer | Choice |
|---|---|
| Shell | Tauri **v2** (NOT v1: APIs differ, check v2 docs) |
| Backend | Rust (stable), `tokio` via `tauri::async_runtime`, `serde`, `rand`, `chrono` |
| Frontend | Svelte 5 (runes) + TypeScript + Vite (settings window only) |
| Package manager | `pnpm` |
| Plugins | `tauri-plugin-notification`, `tauri-plugin-autostart`, `tauri-plugin-store`, `tauri-plugin-single-instance` |
| Targets | Windows 10+, macOS 12+, Linux (Ubuntu/Fedora, GNOME + KDE) |

## 3. Commands

```bash
pnpm install                 # install JS deps
pnpm tauri dev               # run app in dev mode
pnpm tauri build             # production bundle
pnpm check                   # svelte-check + tsc
pnpm lint                    # eslint + prettier --check
cargo fmt --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

**Definition of done for any task**: `cargo fmt`, `cargo clippy -D warnings`, `cargo test`,
`pnpm check` and `pnpm lint` all pass, and the feature works in `pnpm tauri dev`.

## 4. Repository layout

```
heckler/
├─ AGENTS.md  CLAUDE.md  README.md
├─ docs/
│  ├─ PRD.md            # what & why (source of truth for requirements)
│  ├─ ARCHITECTURE.md   # how (modules, data flow, IPC contract)
│  ├─ MESSAGES.md       # message bank schema + content rules
│  └─ TASKS.md          # ordered backlog with checkboxes
├─ src/                 # Svelte frontend (settings UI only)
│  ├─ App.svelte
│  ├─ main.ts
│  └─ lib/ (api.ts, types.ts, components/)
└─ src-tauri/
   ├─ Cargo.toml  tauri.conf.json
   ├─ capabilities/default.json
   ├─ resources/messages.json
   └─ src/
      ├─ main.rs        # thin entry, calls lib::run()
      ├─ lib.rs         # builder, plugins, setup
      ├─ state.rs       # AppState (settings, runtime status)
      ├─ settings.rs    # Settings struct, defaults, load/save
      ├─ messages.rs    # load bank, filter, pick (pure, testable)
      ├─ scheduler.rs   # random-interval loop (pure fn + async loop)
      ├─ notify.rs      # send native notification
      ├─ tray.rs        # tray icon + menu
      └─ commands.rs    # #[tauri::command] handlers
```

## 5. Golden rules

1. **Rust is the source of truth.** Scheduling, settings, message picking and notifications
   live in Rust. The frontend only displays state and calls commands. The app MUST keep
   working with the settings window closed (it is closed 99% of the time).
2. **The settings window is hidden by default**, and closing it hides it (never quits).
   Quit only via tray menu "Quit".
3. **Keep logic pure and testable.** `next_delay(...)`, `pick_message(...)`, `is_quiet_hour(...)`
   take their inputs (RNG, current time) as parameters and have unit tests.
4. **Respect the user.** Pause, Snooze and Quit must always be reachable from the tray.
   Never bypass paused state, quiet hours or Do Not Disturb.
5. **Content policy** in `docs/MESSAGES.md` is binding. Trolling is playful, never hateful.
6. **Small, reviewable changes.** One task from `docs/TASKS.md` at a time. Tick the box when done.

## 6. Code conventions

### Rust
- Edition 2021+, `rustfmt` defaults, zero clippy warnings.
- No `unwrap()`/`expect()` outside tests and `main`/setup where failure is fatal. Use
  `Result<T, AppError>` with `thiserror`; commands return `Result<T, String>` (serialize error).
- No blocking calls inside async tasks. Use `tokio::time::sleep`, `tokio::sync::{watch, Notify}`.
- Log with the `log` crate (`tauri-plugin-log` in dev). No `println!`.
- Settings structs derive `Serialize, Deserialize, Clone, Debug` and use `#[serde(default)]`
  so old settings files keep loading after upgrades.
- Command names are `snake_case`; JS side uses camelCase args (Tauri converts them).

### TypeScript / Svelte
- Svelte 5 runes (`$state`, `$derived`, `$effect`). No legacy `export let` / stores in new code.
- Strict TypeScript, no `any`. Types in `src/lib/types.ts` mirror Rust structs exactly.
- All `invoke` calls go through `src/lib/api.ts`. Never call `invoke` from components.
- Plain CSS with CSS variables, support `prefers-color-scheme`. No UI framework unless asked.
- UI strings are English for v1.

### Git
- Conventional Commits (`feat:`, `fix:`, `chore:`, `docs:`, `refactor:`, `test:`).
- Never commit secrets, signing keys, or `target/`, `node_modules/`, `dist/`.

## 7. Tauri v2 specifics (common agent mistakes)

- Permissions are explicit: every plugin API needs an entry in `src-tauri/capabilities/default.json`
  (e.g. `notification:default`, `autostart:allow-enable`, `autostart:allow-disable`,
  `autostart:allow-is-enabled`, `store:default`, `core:default`). A "not allowed" error means a
  missing permission, not a bug in your code.
- Plugins are registered in `lib.rs` with `.plugin(...)`. JS packages are `@tauri-apps/plugin-*`.
- Tray requires Cargo feature `tray-icon` on the `tauri` crate.
- Use `tauri::async_runtime::spawn`, not `tokio::spawn` directly, in setup.
- Intercept window close: `on_window_event` -> `CloseRequested` -> `api.prevent_close()` + `window.hide()`.
- macOS: hide Dock icon with `app.set_activation_policy(ActivationPolicy::Accessory)`.
- `single-instance` plugin must be registered **first**.
- Do not invent Tauri APIs. If unsure, check https://v2.tauri.app and the plugin docs.

## 8. Platform gotchas

- **macOS**: notifications need user permission (request at first run). In `tauri dev` they appear
  under the terminal's identity; test final branding with a built bundle.
- **Windows**: in dev, notifications show a generic/PowerShell app name. Real name/icon only
  after install. Identifier in `tauri.conf.json` must be set and stable.
- **Linux**: tray needs `libayatana-appindicator3`; notifications need a running
  notification daemon (libnotify). GNOME hides legacy tray icons without an extension, so
  document it in README rather than working around it.

## 9. Boundaries

**Always**
- Read the relevant doc before implementing. Update docs when behavior changes.
- Add/adjust unit tests for any change in `scheduler.rs`, `messages.rs`, `settings.rs`.
- Keep the app idle-cheap: no polling loops under 1 s, no busy waiting.

**Ask first**
- Adding a dependency (Rust crate or npm package).
- Changing the stack, the IPC contract, the settings schema (needs a migration note), or app identifier.
- Any network access, telemetry, or auto-update.

**Never**
- Add telemetry, analytics, or network calls in v1. The app is fully offline.
- Read user files, activity, clipboard, or screen content in v1.
- Disable the Pause/Quit controls, spam notifications faster than the configured minimum,
  or add messages violating `docs/MESSAGES.md`.
- Use `unsafe`, `eval`, or remote code/content loading. Keep the CSP strict.

## 10. Working loop for the agent

1. Open `docs/TASKS.md`, take the **first unchecked task**.
2. Re-read the related PRD requirement (IDs like `FR-3`) and architecture section.
3. Plan in a few lines, implement, run the Definition of Done commands.
4. Tick the task, commit with a Conventional Commit message, summarize what changed.
5. If a requirement is ambiguous, pick the simplest option, note it in
   `docs/PRD.md` under "Open questions", and continue. Don't block on trivia.
