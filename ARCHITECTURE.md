# ARCHITECTURE

How Heckler is built. Requirements live in `docs/PRD.md`; rules for agents in `AGENTS.md`.

## 1. Overview

```
┌────────────────────────── Tauri process ──────────────────────────┐
│                                                                    │
│  Rust core                                    Webview (hidden)     │
│  ┌───────────┐  watch channel  ┌───────────┐   ┌───────────────┐   │
│  │ Settings  │───────────────▶│ Scheduler │   │ Svelte UI     │   │
│  │ (store)   │◀──────┐         │ (tokio)   │   │ settings only │   │
│  └───────────┘       │         └─────┬─────┘   └──────┬────────┘   │
│        ▲             │               │ fire           │ invoke     │
│        │ commands    │               ▼                ▼            │
│  ┌─────┴─────┐       │         ┌───────────┐   ┌───────────┐       │
│  │ commands  │◀──────┴─────────│ messages  │   │ api.ts    │       │
│  └─────┬─────┘                 └─────┬─────┘   └───────────┘       │
│        │                             ▼                              │
│  ┌─────▼─────┐                 ┌───────────┐                       │
│  │   tray    │                 │  notify   │──▶ OS notification    │
│  └───────────┘                 └───────────┘                       │
└────────────────────────────────────────────────────────────────────┘
```

Key idea: the **scheduler runs in Rust** and does not depend on the webview being alive.

## 2. Modules (src-tauri/src)

### `settings.rs`
- `Settings` struct (see PRD §7), `#[serde(rename_all = "camelCase", default)]`.
- `Settings::default()` matches PRD defaults.
- `load(app) -> Settings`, `save(app, &Settings)` using `tauri-plugin-store` (`settings.json`).
- `validate(&mut Settings)`: clamp `minMinutes >= 1`, ensure `maxMinutes >= minMinutes`,
  at least one category enabled (else re-enable all).

### `state.rs`
```rust
pub struct AppState {
    pub settings: tokio::sync::watch::Sender<Settings>, // single writer = commands
    pub runtime: std::sync::Mutex<Runtime>,             // next_fire_at, last_ids ring buffer
    pub bank: std::sync::Arc<Vec<Message>>,             // built-in + custom
}
pub struct Runtime { pub next_fire_at: Option<chrono::DateTime<chrono::Local>>, pub recent: VecDeque<String> }
```
Managed with `app.manage(AppState { .. })`.

### `messages.rs`
```rust
pub struct Message { pub id: String, pub text: String, pub category: Category,
                     pub intensity: u8, pub lang: String }
pub fn load_builtin(app: &AppHandle) -> Vec<Message>;       // resources/messages.json
pub fn load_custom(app: &AppHandle) -> Vec<Message>;        // app data dir, optional
pub fn pick<'a>(bank: &'a [Message], s: &Settings, recent: &VecDeque<String>,
                rng: &mut impl Rng) -> Option<&'a Message>;  // PURE
```
Invalid entries are skipped with a warning log, never a crash.

### `scheduler.rs`
```rust
pub fn next_delay(min: u32, max: u32, rng: &mut impl Rng) -> Duration;     // PURE
pub fn is_quiet(now: NaiveTime, start: NaiveTime, end: NaiveTime) -> bool; // PURE, midnight-aware
pub fn next_allowed_time(target: DateTime<Local>, s: &Settings) -> DateTime<Local>; // PURE, pushes out of quiet/snooze
pub async fn run(app: AppHandle, mut rx: watch::Receiver<Settings>);
```
Loop:
1. Compute `target = now + next_delay(...)`, then `target = next_allowed_time(target, &settings)`.
2. Store `target` in `Runtime.next_fire_at` (for tray tooltip).
3. `tokio::select!` on `sleep_until(target)` vs `rx.changed()`.
   - Settings changed -> recompute (go to 1).
4. On wake: re-check wall clock (`Local::now() >= target`, handles OS sleep). If paused/snoozed,
   skip and recompute. Otherwise `messages::pick` -> `notify::send` -> push id to `recent`.
5. Never fire twice for the same target. Never loop faster than 1 s.

Use wall-clock targets, not summed sleeps, so suspend/resume doesn't produce bursts.

### `notify.rs`
```rust
pub fn send(app: &AppHandle, title: &str, body: &str) -> Result<(), AppError>;
pub fn ensure_permission(app: &AppHandle) -> Result<bool, AppError>;
```
Wraps `tauri-plugin-notification` (`app.notification().builder()...show()`).

### `tray.rs`
Builds the tray with `TrayIconBuilder`. Menu items (ids in parentheses):
`status` (disabled label) · `pause_toggle` · `snooze_1h` · `snooze_4h` · `snooze_tomorrow` ·
`test` · `settings` · separator · `quit`.
Left click on tray opens the settings window (not on Linux where it's unsupported; menu only).
`tray::refresh(app)` updates labels/tooltip; called on settings change and after each fire.

### `commands.rs`
See IPC contract below. Every command validates input, mutates via `AppState`, persists, and
emits `settings-changed`.

### `lib.rs`
Order matters:
1. `single_instance` plugin (on second launch: show settings window).
2. `store`, `notification`, `autostart` plugins.
3. `setup`: load settings + bank, `manage(AppState)`, build tray, spawn scheduler,
   set macOS activation policy to Accessory, first-run logic.
4. `on_window_event`: intercept `CloseRequested` -> hide.
5. `invoke_handler(generate_handler![...])`.

## 3. IPC contract

Types mirror between `settings.rs` and `src/lib/types.ts`.

### Commands

| Command | Args | Returns | Notes |
|---|---|---|---|
| `get_settings` | none | `Settings` | |
| `update_settings` | `settings: Settings` | `Settings` | validates, saves, wakes scheduler |
| `get_status` | none | `Status` | `{ paused, snoozeUntil, nextFireAt, bankSize }` |
| `set_paused` | `paused: bool` | `Status` | |
| `snooze` | `minutes: u32` or `untilTomorrow: bool` | `Status` | |
| `send_test_notification` | none | `()` | bypasses pause/quiet hours (explicit user action) |
| `set_autostart` | `enabled: bool` | `bool` | wraps autostart plugin |
| `add_custom_message` | `text, category, intensity` | `Message` | P2 |
| `remove_custom_message` | `id: String` | `()` | P2 |
| `list_custom_messages` | none | `Message[]` | P2 |

### Events (Rust -> JS)
- `settings-changed` payload `Settings`
- `status-changed` payload `Status`

## 4. Data & storage

| What | Where | Format |
|---|---|---|
| Settings | app config dir `settings.json` (plugin-store) | JSON, camelCase |
| Built-in messages | bundled `resources/messages.json` | see `docs/MESSAGES.md` |
| Custom messages | app data dir `custom_messages.json` | same schema |

Schema evolution: add fields with `#[serde(default)]`. If a breaking change is unavoidable,
add `schemaVersion` and a migration function; ask before doing it.

## 5. Frontend structure

```
src/
├─ main.ts            # mounts App
├─ App.svelte         # layout + sections
└─ lib/
   ├─ api.ts          # typed wrappers around invoke + event listeners
   ├─ types.ts        # Settings, Status, Message, Category
   └─ components/     # FrequencyForm, CategoryPicker, QuietHours, TestButton...
```
State: a single `$state` object hydrated by `getSettings()` and updated by `settings-changed`.
Edits call `updateSettings` debounced (300 ms).

## 6. Security

- CSP: `default-src 'self'; style-src 'self' 'unsafe-inline'` (tighten if possible), no remote origins.
- Capabilities limited to the settings window (`windows: ["main"]`) and the permissions listed in AGENTS.md §7.
- No `shell`, `fs`, `http` plugins in v1.

## 7. Testing strategy

- **Unit (Rust)**: `next_delay` bounds, `is_quiet` (incl. across midnight, equal start/end),
  `next_allowed_time` (quiet + snooze), `pick` (category filter, intensity, recent exclusion,
  empty bank -> `None`), settings validation, message JSON parsing (invalid entries skipped).
  Use a seeded `StdRng` for determinism.
- **Manual smoke checklist** per release: first-run permission, test notification, pause/resume,
  snooze, quiet hours, autostart on/off, close window keeps app alive, second launch focuses window,
  quit from tray.
- **CI**: GitHub Actions matrix (ubuntu, windows, macos): fmt, clippy, test, `pnpm check`, `tauri build`.

## 8. Packaging

- Identifier: `com.heckler.app` (change once, early; changing later breaks autostart/notification identity).
- Bundles: `msi`/`nsis`, `dmg`/`app`, `deb`/`AppImage`.
- Icons generated from a single 1024×1024 PNG via `pnpm tauri icon`.
- Signing/notarization: out of scope for v1, note in README.
