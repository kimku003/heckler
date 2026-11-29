use chrono::{DateTime, Days, Local, LocalResult, NaiveDate, NaiveTime, TimeZone};
use rand::{RngExt, SeedableRng, rngs::StdRng};
use tauri::{AppHandle, Manager};
use thiserror::Error;
use tokio::sync::watch;

use crate::{
    messages::{Category, pick},
    state::AppState,
};

#[derive(Clone, Debug)]
pub struct ScheduleSettings {
    pub min_minutes: u32,
    pub max_minutes: u32,
}

impl Default for ScheduleSettings {
    fn default() -> Self {
        Self {
            min_minutes: 20,
            max_minutes: 90,
        }
    }
}

#[derive(Debug, Error, Eq, PartialEq)]
pub enum SchedulerError {
    #[error("quiet-hours end date is out of range")]
    DateOutOfRange,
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

pub async fn run(app: AppHandle, mut settings: watch::Receiver<ScheduleSettings>) {
    let mut rng = StdRng::seed_from_u64(rand::rng().random());

    'schedule: loop {
        let current_settings = settings.borrow().clone();
        let delay = next_delay(
            current_settings.min_minutes,
            current_settings.max_minutes,
            &mut rng,
        );
        let delay = match chrono::Duration::from_std(delay) {
            Ok(delay) => delay,
            Err(error) => {
                log::error!("failed to convert scheduler delay: {error}");
                return;
            }
        };
        let target = match Local::now().checked_add_signed(delay) {
            Some(target) => target,
            None => {
                log::error!("scheduler target is outside the supported time range");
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

        let Some(state) = app.try_state::<AppState>() else {
            log::error!("application state missing when scheduler fired");
            return;
        };
        let categories = [
            Category::Dev,
            Category::Finance,
            Category::Motivation,
            Category::Wellness,
        ];

        let message = {
            let runtime = match state.runtime.lock() {
                Ok(runtime) => runtime,
                Err(error) => {
                    log::error!("scheduler runtime lock is poisoned: {error}");
                    return;
                }
            };
            pick(&state.bank, &categories, 3, "en", &runtime.recent, &mut rng).cloned()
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
                    let recent_limit = (state.bank.len() / 2).min(20);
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
    true
}

async fn wait_for_target(
    target: DateTime<Local>,
    settings: &mut watch::Receiver<ScheduleSettings>,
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
        ScheduleSettings, WaitOutcome, is_quiet, next_allowed_time, next_delay, wait_for_target,
    };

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

    #[tokio::test]
    async fn settings_change_interrupts_the_current_wait() {
        let (sender, mut receiver) = tokio::sync::watch::channel(ScheduleSettings::default());
        sender
            .send(ScheduleSettings {
                min_minutes: 1,
                max_minutes: 1,
            })
            .expect("scheduler receiver exists");

        let target = Local::now() + chrono::Duration::minutes(10);
        assert_eq!(
            wait_for_target(target, &mut receiver).await,
            WaitOutcome::SettingsChanged
        );
    }
}
