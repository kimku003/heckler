# PRD: Heckler

Status: Draft v1 · Owner: project author · Working name: **Heckler** (placeholder)

## 1. Summary

Heckler is a lightweight cross-platform desktop app that sits in the system tray and sends
native notifications with humorous, sarcastic messages at random intervals. Think of an
annoying-but-lovable friend who keeps roasting you while you work.

## 2. Problem & vision

Desktop notifications are usually boring or stressful. There is room for a small app whose
only purpose is to make the user laugh (or groan) a few times a day.

Vision: **install it, forget it, get surprised.** Zero configuration required, deep
configuration available.

## 3. Target users

- Developers and makers who enjoy dark/dev humor.
- Friend groups who want to prank each other ("install this on his laptop").
- Anyone who wants a quirky, self-deprecating motivation tool.

## 4. Goals and non-goals

### Goals
- G1: Works out of the box: launch, and trolls start arriving at sensible intervals.
- G2: Tiny footprint (idle RAM < 60 MB, CPU ~0%, installer < 15 MB).
- G3: Feels native on Windows, macOS and Linux (native notifications, tray, autostart).
- G4: User is always in control (pause, snooze, quit, quiet hours).
- G5: Funny, well-curated message bank with easy extension.

### Non-goals (v1)
- No accounts, cloud sync, telemetry, or any network access.
- No AI-generated messages, no reading of user activity or files.
- No mobile apps.
- No auto-update (manual download for v1).

## 5. User stories

- US1: As a user, I install the app and receive my first troll within the configured delay, without opening any settings.
- US2: As a user, I can pause trolls for 1 hour or until tomorrow from the tray in two clicks.
- US3: As a user, I can set how often I get messages (min/max interval).
- US4: As a user, I can pick categories (dev, finance, motivation, wellness) and a maximum "spiciness".
- US5: As a user, I can set quiet hours so I'm not trolled at night.
- US6: As a user, I can add my own messages.
- US7: As a user, I can make the app launch at login.
- US8: As a user, I can trigger a test notification to check that notifications work on my system.
- US9: As a user, I never see the same message twice in a short window.

## 6. Functional requirements

| ID | Requirement | Priority |
|---|---|---|
| FR-1 | App runs as a tray app. Closing the settings window hides it; only tray "Quit" exits. | P0 |
| FR-2 | Only one instance runs at a time; launching again opens the settings window. | P0 |
| FR-3 | A Rust scheduler fires notifications at a random delay uniformly drawn in `[minMinutes, maxMinutes]`, recomputed after each fire and after settings change. | P0 |
| FR-4 | Each notification has a title (app name or category label) and body (the message). | P0 |
| FR-5 | Message picker filters by enabled categories, max intensity and language, and avoids the last N shown messages (N = min(20, bankSize / 2)). | P0 |
| FR-6 | Tray menu: status line, Pause / Resume, Snooze (1 h, 4 h, until tomorrow 08:00), Send test, Settings…, Quit. | P0 |
| FR-7 | Settings are persisted locally and applied live without restart. | P0 |
| FR-8 | Quiet hours (start/end, may cross midnight): no notifications fire inside the window. | P1 |
| FR-9 | Autostart toggle (off by default). | P1 |
| FR-10 | First-run: request notification permission (macOS/Linux as needed) and show one welcome notification. | P1 |
| FR-11 | Custom messages: user can add/remove messages stored in app data dir (`custom_messages.json`), merged with the built-in bank. | P2 |
| FR-12 | "Send test notification" button in settings. | P1 |
| FR-13 | Skip a notification (do not fire) when the OS reports Do Not Disturb, if the platform API allows it cheaply; otherwise ignore. | P3 |
| FR-14 | Tray icon tooltip shows next fire time (e.g., "Next roast in ~34 min"). | P2 |

## 7. Settings and defaults

| Key | Type | Default | Notes |
|---|---|---|---|
| `minMinutes` | int | 20 | min 1 (hard floor 1 to prevent spam) |
| `maxMinutes` | int | 90 | must be >= `minMinutes` |
| `categories` | string[] | all | `dev`, `finance`, `motivation`, `wellness` |
| `maxIntensity` | 1..3 | 2 | 1 = gentle, 2 = spicy, 3 = brutal |
| `language` | string | `en` | v1 ships `en` only |
| `quietHours.enabled` | bool | true | |
| `quietHours.start` / `end` | `HH:MM` | `22:00` / `08:00` | local time; equal values disable the quiet window |
| `paused` | bool | false | runtime, persisted |
| `snoozeUntil` | ISO datetime or null | null | runtime, persisted |
| `autostart` | bool | false | via plugin |
| `showWelcome` | bool | true | cleared after first-run |

Settings JSON uses `camelCase`. Unknown/missing keys fall back to defaults.

## 8. UX

- **Tray** is the primary interface. Icon is monochrome-friendly (template image on macOS).
- **Settings window**: single small window (~420×560), sections: Frequency, Content, Quiet hours,
  System (autostart), and a "Send test" button. Live-saving, no "Apply" button.
- **Tone of the app UI itself**: light sarcasm is welcome ("Pause (coward)"), but labels remain clear.
- **Accessibility**: keyboard navigable, sufficient contrast, respects light/dark theme.

## 9. Content policy (summary, full rules in `docs/MESSAGES.md`)

Playful roasting only. No slurs, no targeting of protected characteristics, no sexual content,
no encouragement of self-harm, no real person names. "Get rich or die trying" style idioms are fine;
anything that reads as a genuine wish of harm is not.

## 10. Non-functional requirements

- Performance: idle CPU ~0%, RAM < 60 MB, startup to tray < 1.5 s.
- Reliability: scheduler survives sleep/wake (re-evaluate after wake; use wall-clock targets, not
  accumulated sleeps) and never double-fires.
- Privacy: fully offline, no data leaves the machine.
- Security: strict CSP, minimal capabilities, no remote content.
- Portability: CI builds for Windows, macOS (arm64 + x64), Linux (deb/AppImage).

## 11. Success metrics (personal project)

- Cold install to first troll with zero config: works on all 3 OS.
- Zero crashes over a 24 h soak test.
- At least 150 quality messages in the bank by v1.0; the current bank contains 152.

## 12. Milestones

See `docs/TASKS.md` for the detailed backlog.

- M0 Project scaffold · M1 Tray + notifications · M2 Scheduler + messages
- M3 Settings UI + persistence · M4 Quiet hours, snooze, autostart, first-run
- M5 Custom messages, polish, packaging/CI

## 13. Open questions

- Final app name and icon.
- Should intensity 3 be opt-in behind a confirmation in settings?
- Sound on notifications: default silent, add toggle later?
- Localization: French message pack in v1.1?
- Click action on notification: open settings, or nothing?
