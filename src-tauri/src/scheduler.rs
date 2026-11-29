use chrono::{DateTime, Days, Local, LocalResult, NaiveDate, NaiveTime, TimeZone};
use rand::{RngExt, SeedableRng, rngs::StdRng};
use tauri::{AppHandle, Manager};
use thiserror::Error;
use tokio::sync::watch;

use crate::{messages::pick, settings::Settings, state::AppState};

#[derive(Debug, Error, Eq, PartialEq)]
pub enum SchedulerError {
    #[error("quiet-hours end date is out of range")]
    DateOutOfRange,
    #[error("quiet-hours settings contain an invalid time")]
    InvalidQuietHours,
    #[error("scheduler target is outside the supported time range")]
    TargetOutOfRange,
}

#[derive(Debug, Eq, PartialEq)]
enum WaitOutcome {
    TargetReached,
    SettingsChanged,
    SenderClosed,
    Failed,
}

pub fn next_delay(
    min_minutes: u32,
    max_minutes: u32,
    rng: &mut impl RngExt,
) -> std::time::Duration {
    let min_minutes = min_minutes.max(1);
    let max_minutes = max_minutes.max(min_minutes);
    let minutes = rng.random_range(u64::from(min_minutes)..=u64::from(max_minutes));
    std::time::Duration::from_secs(minutes * 60)
}

pub fn is_quiet(now: NaiveTime, start: NaiveTime, end: NaiveTime) -> bool {
    if start == end {
        return false;
    }

    if start < end {
        now >= start && now < end
    } else {
        now >= start || now < end
    }
}

pub fn next_allowed_time(
    target: DateTime<Local>,
    quiet_hours: Option<(NaiveTime, NaiveTime)>,
    snooze_until: Option<DateTime<Local>>,
) -> Result<DateTime<Local>, SchedulerError> {
    let mut allowed = snooze_until
        .filter(|snooze_until| snooze_until > &target)
        .unwrap_or(target);

    if let Some((start, end)) = quiet_hours
        && is_quiet(allowed.time(), start, end)
    {
        let end_date = if start > end && allowed.time() >= start {
            allowed
                .date_naive()
                .checked_add_days(Days::new(1))
                .ok_or(SchedulerError::DateOutOfRange)?
        } else {
            allowed.date_naive()
        };
        allowed = local_datetime_at_or_after(end_date, end);
    }

    Ok(allowed)
}

pub fn next_fire_time(
    now: DateTime<Local>,
    settings: &Settings,
    rng: &mut impl RngExt,
) -> Result<DateTime<Local>, SchedulerError> {
    let delay =
        chrono::Duration::from_std(next_delay(settings.min_minutes, settings.max_minutes, rng))
            .map_err(|_| SchedulerError::TargetOutOfRange)?;
    let mut target = now
        .checked_add_signed(delay)
        .ok_or(SchedulerError::TargetOutOfRange)?;
    let snooze_until = settings
        .snooze_until
        .as_deref()
        .and_then(parse_snooze_until);
    target = next_allowed_time(target, None, snooze_until)?;

    let Some(quiet_hours) = quiet_hours_window(settings)? else {
        return Ok(target);
    };

    let allowed = next_allowed_time(target, Some(quiet_hours), None)?;
    if allowed == target {
        return Ok(target);
    }

    let quiet_end_delay =
        chrono::Duration::from_std(next_delay(settings.min_minutes, settings.max_minutes, rng))
            .map_err(|_| SchedulerError::TargetOutOfRange)?;
    let delayed_target = allowed
        .checked_add_signed(quiet_end_delay)
        .ok_or(SchedulerError::TargetOutOfRange)?;
    next_allowed_time(delayed_target, Some(quiet_hours), None)
}

fn quiet_hours_window(
    settings: &Settings,
) -> Result<Option<(NaiveTime, NaiveTime)>, SchedulerError> {
    if !settings.quiet_hours.enabled {
        return Ok(None);
    }

    let start = NaiveTime::parse_from_str(&settings.quiet_hours.start, "%H:%M")
        .map_err(|_| SchedulerError::InvalidQuietHours)?;
    let end = NaiveTime::parse_from_str(&settings.quiet_hours.end, "%H:%M")
        .map_err(|_| SchedulerError::InvalidQuietHours)?;
    Ok(Some((start, end)))
}

fn local_datetime_at_or_after(date: NaiveDate, time: NaiveTime) -> DateTime<Local> {
    let mut local = date.and_time(time);

    loop {
        match Local.from_local_datetime(&local) {
            LocalResult::Single(datetime) => return datetime,
            LocalResult::Ambiguous(first, second) => return first.min(second),
            LocalResult::None => local += chrono::Duration::minutes(1),
        }
    }
}

pub fn tomorrow_at_eight(now: DateTime<Local>) -> Result<DateTime<Local>, SchedulerError> {
    let date = now
        .date_naive()
        .checked_add_days(Days::new(1))
        .ok_or(SchedulerError::DateOutOfRange)?;
    let time = NaiveTime::from_hms_opt(8, 0, 0).ok_or(SchedulerError::DateOutOfRange)?;
    Ok(local_datetime_at_or_after(date, time))
}

pub async fn run(app: AppHandle, mut settings: watch::Receiver<Settings>) {
    let mut rng = StdRng::seed_from_u64(rand::rng().random());

    'schedule: loop {
        let current_settings = settings.borrow().clone();
        if current_settings.paused {
            if !set_next_fire_at(&app, None) {
                return;
            }
            if settings.changed().await.is_err() {
                return;
            }
            continue 'schedule;
        }

        let target = match next_fire_time(Local::now(), &current_settings, &mut rng) {
            Ok(target) => target,
            Err(error) => {
                log::error!("failed to calculate next scheduler target: {error}");
                return;
            }
        };

        if !set_next_fire_at(&app, Some(target)) {
            return;
        }

        match wait_for_target(target, &mut settings).await {
            WaitOutcome::TargetReached => {}
            WaitOutcome::SettingsChanged => continue 'schedule,
            WaitOutcome::SenderClosed | WaitOutcome::Failed => return,
        }

        let current_settings = settings.borrow().clone();
        if !should_fire(&current_settings, Local::now()) {
            continue 'schedule;
        }

        let Some(state) = app.try_state::<AppState>() else {
            log::error!("application state missing when scheduler fired");
            return;
        };
        let current_settings = settings.borrow().clone();

        let (message, bank_size) = {
            let recent = match state.runtime.lock() {
                Ok(runtime) => runtime.recent.clone(),
                Err(error) => {
                    log::error!("scheduler runtime lock is poisoned: {error}");
                    return;
                }
            };
            let bank = match state.bank.read() {
                Ok(bank) => bank,
                Err(error) => {
                    log::error!("message bank read lock is poisoned: {error}");
                    return;
                }
            };
            let message = pick(
                &bank,
                &current_settings.categories,
                current_settings.max_intensity,
                &current_settings.language,
                &recent,
                &mut rng,
            )
            .cloned();
            (message, bank.len())
        };

        if let Some(message) = message {
            match crate::notify::send(&app, "Heckler", &message.text) {
                Ok(()) => {
                    let mut runtime = match state.runtime.lock() {
                        Ok(runtime) => runtime,
                        Err(error) => {
                            log::error!("scheduler runtime lock is poisoned: {error}");
                            return;
                        }
                    };
                    runtime.recent.push_back(message.id);
                    let recent_limit = (bank_size / 2).min(20);
                    while runtime.recent.len() > recent_limit {
                        runtime.recent.pop_front();
                    }
                }
                Err(error) => log::error!("scheduled notification failed: {error}"),
            }
        } else {
            log::warn!("no eligible messages available for scheduled notification");
        }

        if !set_next_fire_at(&app, None) {
            return;
        }
    }
}

fn parse_snooze_until(value: &str) -> Option<DateTime<Local>> {
    match DateTime::parse_from_rfc3339(value) {
        Ok(value) => Some(value.with_timezone(&Local)),
        Err(error) => {
            log::error!("invalid snooze timestamp in settings: {error}");
            None
        }
    }
}

fn should_fire(settings: &Settings, now: DateTime<Local>) -> bool {
    if settings.paused
        || settings
            .snooze_until
            .as_deref()
            .and_then(parse_snooze_until)
            .is_some_and(|snooze_until| snooze_until > now)
    {
        return false;
    }

    match quiet_hours_window(settings) {
        Ok(Some((start, end))) => !is_quiet(now.time(), start, end),
        Ok(None) => true,
        Err(error) => {
            log::error!("cannot validate quiet hours before firing: {error}");
            false
        }
    }
}

fn set_next_fire_at(app: &AppHandle, target: Option<DateTime<Local>>) -> bool {
    let Some(state) = app.try_state::<AppState>() else {
        log::error!("application state missing while updating next-fire time");
        return false;
    };

    match state.runtime.lock() {
        Ok(mut runtime) => runtime.next_fire_at = target,
        Err(error) => {
            log::error!("scheduler runtime lock is poisoned: {error}");
            return false;
        }
    }

    crate::tray::refresh(app);
    if let Err(error) = crate::commands::emit_status(app) {
        log::error!("failed to emit scheduler status: {error}");
    }
    true
}

async fn wait_for_target(
    target: DateTime<Local>,
    settings: &mut watch::Receiver<Settings>,
) -> WaitOutcome {
    loop {
        let now = Local::now();
        if now >= target {
            return WaitOutcome::TargetReached;
        }

        let remaining = match target.signed_duration_since(now).to_std() {
            Ok(remaining) => remaining,
            Err(error) => {
                log::error!("failed to calculate remaining scheduler delay: {error}");
                return WaitOutcome::Failed;
            }
        };

        tokio::select! {
            _ = tokio::time::sleep(remaining) => {}
            result = settings.changed() => {
                return if result.is_ok() {
                    WaitOutcome::SettingsChanged
                } else {
                    WaitOutcome::SenderClosed
                };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use chrono::{Datelike, Local, NaiveTime, TimeZone};
    use rand::{SeedableRng, rngs::StdRng};

    use super::{
        WaitOutcome, is_quiet, next_allowed_time, next_delay, next_fire_time, should_fire,
        tomorrow_at_eight, wait_for_target,
    };
    use crate::settings::{QuietHours, Settings};

    fn local_datetime(hour: u32, minute: u32) -> chrono::DateTime<Local> {
        Local
            .with_ymd_and_hms(2026, 1, 15, hour, minute, 0)
            .single()
            .expect("test datetime is valid")
    }

    fn time(hour: u32, minute: u32) -> NaiveTime {
        NaiveTime::from_hms_opt(hour, minute, 0).expect("test time is valid")
    }

    #[test]
    fn next_delay_stays_within_inclusive_minimum_and_maximum() {
        let mut rng = StdRng::seed_from_u64(42);

        for _ in 0..100 {
            let delay = next_delay(20, 90, &mut rng);
            assert!((20 * 60..=90 * 60).contains(&delay.as_secs()));
        }
    }

    #[test]
    fn next_delay_enforces_the_one_minute_floor() {
        let mut rng = StdRng::seed_from_u64(1);

        assert_eq!(next_delay(0, 0, &mut rng).as_secs(), 60);
    }

    #[test]
    fn quiet_hours_handle_normal_and_midnight_crossing_windows() {
        assert!(is_quiet(time(23, 0), time(22, 0), time(8, 0)));
        assert!(is_quiet(time(7, 59), time(22, 0), time(8, 0)));
        assert!(!is_quiet(time(8, 0), time(22, 0), time(8, 0)));
        assert!(is_quiet(time(13, 0), time(12, 0), time(14, 0)));
        assert!(!is_quiet(time(14, 0), time(12, 0), time(14, 0)));
    }

    #[test]
    fn equal_quiet_hour_boundaries_disable_the_window() {
        assert!(!is_quiet(time(12, 0), time(22, 0), time(22, 0)));
    }

    #[test]
    fn next_allowed_time_moves_targets_past_quiet_hours_and_snooze() {
        let target = local_datetime(21, 0);
        let snooze = local_datetime(23, 0);
        let allowed = next_allowed_time(target, Some((time(22, 0), time(8, 0))), Some(snooze))
            .expect("target date is in range");

        assert_eq!(allowed.date_naive().day(), 16);
        assert_eq!(allowed.time(), time(8, 0));
    }

    #[test]
    fn next_allowed_time_uses_snooze_when_outside_quiet_hours() {
        let target = local_datetime(9, 0);
        let snooze = local_datetime(10, 0);
        let allowed = next_allowed_time(target, Some((time(22, 0), time(8, 0))), Some(snooze))
            .expect("target date is in range");

        assert_eq!(allowed, snooze);
    }

    #[test]
    fn tomorrow_at_eight_uses_the_next_local_calendar_day() {
        let now = local_datetime(21, 0);
        let target = tomorrow_at_eight(now).expect("next day is in range");

        assert_eq!(target.date_naive().day(), 16);
        assert_eq!(target.time(), time(8, 0));
    }

    #[test]
    fn scheduler_rejects_paused_and_future_snoozed_settings() {
        let now = local_datetime(9, 0);
        let paused = Settings {
            paused: true,
            ..Settings::default()
        };
        assert!(!should_fire(&paused, now));

        let snoozed = Settings {
            snooze_until: Some((now + chrono::Duration::minutes(1)).to_rfc3339()),
            ..Settings::default()
        };
        assert!(!should_fire(&snoozed, now));

        let resumed = Settings {
            snooze_until: Some((now - chrono::Duration::minutes(1)).to_rfc3339()),
            ..Settings::default()
        };
        assert!(should_fire(&resumed, now));
    }

    #[test]
    fn next_fire_time_waits_until_quiet_hours_end_then_adds_a_random_delay() {
        let now = local_datetime(21, 50);
        let settings = Settings {
            min_minutes: 30,
            max_minutes: 30,
            quiet_hours: QuietHours {
                enabled: true,
                start: "22:00".to_owned(),
                end: "08:00".to_owned(),
            },
            ..Settings::default()
        };
        let mut rng = StdRng::seed_from_u64(42);

        let target = next_fire_time(now, &settings, &mut rng).expect("target is in range");

        assert_eq!(target.date_naive().day(), 16);
        assert_eq!(target.time(), time(8, 30));
    }

    #[test]
    fn next_fire_time_keeps_the_random_target_when_quiet_hours_are_disabled() {
        let now = local_datetime(21, 50);
        let settings = Settings {
            min_minutes: 30,
            max_minutes: 30,
            quiet_hours: QuietHours {
                enabled: false,
                ..QuietHours::default()
            },
            ..Settings::default()
        };
        let mut rng = StdRng::seed_from_u64(42);

        let target = next_fire_time(now, &settings, &mut rng).expect("target is in range");

        assert_eq!(target, now + chrono::Duration::minutes(30));
    }

    #[test]
    fn next_fire_time_handles_quiet_windows_longer_than_the_random_delay() {
        let now = local_datetime(23, 50);
        let settings = Settings {
            min_minutes: 30,
            max_minutes: 30,
            quiet_hours: QuietHours {
                enabled: true,
                start: "00:00".to_owned(),
                end: "23:59".to_owned(),
            },
            ..Settings::default()
        };
        let mut rng = StdRng::seed_from_u64(42);

        let target = next_fire_time(now, &settings, &mut rng).expect("target is in range");

        assert_eq!(target.date_naive().day(), 17);
        assert_eq!(target.time(), time(23, 59));
    }

    #[test]
    fn scheduler_rejects_firing_inside_enabled_quiet_hours() {
        let now = local_datetime(23, 0);
        let settings = Settings {
            quiet_hours: QuietHours {
                enabled: true,
                start: "22:00".to_owned(),
                end: "08:00".to_owned(),
            },
            ..Settings::default()
        };

        assert!(!should_fire(&settings, now));
    }

    #[tokio::test]
    async fn settings_change_interrupts_the_current_wait() {
        let (sender, mut receiver) = tokio::sync::watch::channel(Settings::default());
        sender
            .send(Settings {
                min_minutes: 1,
                max_minutes: 1,
                ..Settings::default()
            })
            .expect("scheduler receiver exists");

        let target = Local::now() + chrono::Duration::minutes(10);
        assert_eq!(
            wait_for_target(target, &mut receiver).await,
            WaitOutcome::SettingsChanged
        );
    }
}
