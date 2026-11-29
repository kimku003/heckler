use chrono::{DateTime, Days, Local, LocalResult, NaiveDate, NaiveTime, TimeZone};
use rand::RngExt;
use thiserror::Error;

#[derive(Debug, Error, Eq, PartialEq)]
pub enum SchedulerError {
    #[error("quiet-hours end date is out of range")]
    DateOutOfRange,
}

pub fn next_delay(
    min_minutes: u32,
    max_minutes: u32,
    rng: &mut impl RngExt,
) -> std::time::Duration {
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

#[cfg(test)]
mod tests {
    use chrono::{Datelike, Local, NaiveTime, TimeZone};
    use rand::{SeedableRng, rngs::StdRng};

    use super::{is_quiet, next_allowed_time, next_delay};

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
}
