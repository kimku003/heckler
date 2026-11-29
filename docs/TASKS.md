# TASKS

Ordered backlog. The agent takes the **first unchecked task**, completes it
(see Definition of Done in `AGENTS.md`), ticks the box, and commits.
Each task lists acceptance criteria (AC).

## M0: Scaffold

- [x] **T0.1 Create project.** `pnpm create tauri-app` with Svelte + TypeScript (Tauri v2), name `heckler`,
      identifier `com.heckler.app`. Add `pnpm check` and `pnpm lint` scripts (eslint + prettier).
  - AC: `pnpm tauri dev` opens a window; `pnpm check` and `pnpm lint` pass.
- [x] **T0.2 Add Rust deps and plugins.** `tauri` feature `tray-icon`; `tauri-plugin-notification`,
      `-autostart`, `-store`, `-single-instance`; crates `serde`, `serde_json`, `tokio` (via tauri runtime),
      `rand`, `chrono`, `thiserror`, `log`. JS: matching `@tauri-apps/plugin-*`.
  - AC: builds clean; `capabilities/default.json` contains the permissions from AGENTS.md §7.
- [x] **T0.3 Repo hygiene.** `.gitignore`, `.editorconfig`, GitHub Actions CI (fmt, clippy, test, check) on 3 OS.
  - AC: CI green on a fresh push.

## M1: Tray + notifications

- [x] **T1.1 Hidden-by-default window.** Main window `visible: false`, size ~420×560, close = hide.
  - AC: app launches with no window; closing the window never exits the app.
- [x] **T1.2 Tray icon + minimal menu.** Items: Send test, Settings…, Quit. Placeholder monochrome icon.
  - AC: tray visible on all OS; "Settings…" shows window; "Quit" exits.
- [x] **T1.3 `notify.rs`.** `send` + `ensure_permission`. "Send test" shows "You suck at programming."
  - AC: native notification appears on the dev OS; errors are logged, not panicked.
- [x] **T1.4 Single instance.** Second launch shows settings window.
  - AC: launching twice yields one process.
- [x] **T1.5 macOS Accessory policy** (no Dock icon).
  - AC: macOS shows no Dock icon, tray works.

## M2: Messages + scheduler

- [x] **T2.1 Message bank.** Add `resources/messages.json` (seed provided), `messages.rs` loader, bundle resource in `tauri.conf.json`.
  - AC: unit test validates schema, ids unique, text <= 140 chars, categories valid.
- [x] **T2.2 `pick`.** Pure picker with category/intensity/lang filter and recent-exclusion.
  - AC: tests with seeded RNG cover filters, exclusion, empty result.
- [x] **T2.3 `scheduler.rs` pure functions.** `next_delay`, `is_quiet`, `next_allowed_time`.
  - AC: tests incl. midnight-crossing quiet hours and snooze.
- [x] **T2.4 Scheduler loop.** Tokio loop with `select!` on sleep vs settings change; wall-clock targets.
  - AC: with min=max=1 minute, a notification fires roughly each minute; changing settings re-plans immediately; no double-fire.
- [x] **T2.5 Runtime state.** `AppState`, `Runtime`, recent ring buffer, `next_fire_at`.
  - AC: tray status line shows "Next roast in ~N min".

## M3: Settings + persistence + UI

- [x] **T3.1 `settings.rs`.** Struct, defaults, validation, load/save via plugin-store.
  - AC: tests for validation; settings survive restart.
- [x] **T3.2 Commands.** `get_settings`, `update_settings`, `get_status`, `send_test_notification`; events emitted.
  - AC: callable from JS; errors are readable strings.
- [x] **T3.3 Frontend API layer.** `types.ts`, `api.ts`, event listeners, hydrated `$state`.
  - AC: no `invoke` outside `api.ts`.
- [x] **T3.4 Settings UI.** Frequency (min/max), categories, intensity, test button; live-save debounced; light/dark.
  - AC: edits apply live and persist; invalid ranges are prevented in UI and clamped in Rust.

## M4: Control and system integration

- [x] **T4.1 Pause / Resume / Snooze** in tray and commands (1 h, 4 h, until tomorrow 08:00).
  - AC: no notifications while paused/snoozed; tray labels update; state persists across restarts.
- [x] **T4.2 Quiet hours** (settings + scheduler).
  - AC: no fire inside window; next fire is pushed to window end + random delay.
- [x] **T4.3 Autostart toggle** in settings + command.
  - AC: toggling on/off works on the dev OS; reflects real state on load.
- [x] **T4.4 First-run.** Permission request + one welcome notification, `showWelcome` cleared.
  - AC: occurs once only.

## M5: Polish and release

- [x] **T5.1 Custom messages** (commands + UI list/add/remove, merge into bank).
- [x] **T5.2 Tray tooltip with next-fire time.**
- [ ] **T5.3 Expand bank to >= 150 messages** following `docs/MESSAGES.md`.
- [ ] **T5.4 Icons and branding.** Generate from 1024 px source via `pnpm tauri icon`; macOS template tray icon.
- [ ] **T5.5 Release workflow.** GitHub Actions builds installers for Win/macOS/Linux and attaches to a release.
- [ ] **T5.6 README.** Install, Linux tray requirements, screenshots, content policy, license.
- [ ] **T5.7 24 h soak test** and manual smoke checklist (ARCHITECTURE §7).

## Icebox (not v1)

- French message pack · sound toggle · notification click actions · OS Do-Not-Disturb detection ·
  Easter-egg messages by date (Friday 5 pm, Monday morning) · optional share-a-message export.
