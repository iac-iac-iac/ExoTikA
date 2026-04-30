use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, Timelike, Weekday};

/// Returns the calendar Sunday for the week containing `today` (local date).
pub fn sunday_of_week_containing(today: NaiveDate) -> NaiveDate {
    let off = today.weekday().num_days_from_sunday();
    today - Duration::days(i64::from(off))
}

/// R4-8 (MVP): backup is due if we have not yet fulfilled obligation for `sunday_of_week_containing(today)`.
/// - Any day of week: due if `last_fulfilled < target_sunday`.
/// - Sunday before 18:00: still due (morning window — first opportunity).
/// - After fulfillment, `last_fulfilled` should be set to `target_sunday`.
pub fn backup_is_due(now: DateTime<Local>, last_fulfilled_sunday: Option<NaiveDate>) -> bool {
    let today = now.date_naive();
    let target = sunday_of_week_containing(today);
    let fulfilled = last_fulfilled_sunday.unwrap_or_else(|| {
        NaiveDate::from_ymd_opt(1970, 1, 1).expect("static date")
    });
    if fulfilled >= target {
        return false;
    }
    // Optional: Sunday before 18:00 defers heavy backup to evening if we track "daytime use".
    // MVP: still return true so a morning run is allowed; scheduler may choose hour >= 18 for auto-run only.
    let _is_sunday = today.weekday() == Weekday::Sun;
    let _hour = now.time().hour();
    true
}

/// If today is Sunday and local time is before 18:00, auto-backup may be deferred to evening (R4-8).
pub fn backup_auto_defer_morning_sunday(now: DateTime<Local>) -> bool {
    now.date_naive().weekday() == Weekday::Sun && now.time().hour() < 18
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{DateTime, Local, NaiveDate};

    fn local_dt(y: i32, m: u32, d: u32, hh: u32, mm: u32, ss: u32) -> DateTime<Local> {
        NaiveDate::from_ymd_opt(y, m, d)
            .unwrap()
            .and_hms_opt(hh, mm, ss)
            .unwrap()
            .and_local_timezone(Local)
            .unwrap()
    }

    #[test]
    fn sunday_of_week() {
        // 2026-05-04 is Monday
        let mon = NaiveDate::from_ymd_opt(2026, 5, 4).unwrap();
        let sun = sunday_of_week_containing(mon);
        assert_eq!(sun, NaiveDate::from_ymd_opt(2026, 5, 3).unwrap());
    }

    #[test]
    fn due_after_week_passed() {
        let mon = local_dt(2026, 5, 4, 10, 0, 0);
        let prev_sun = NaiveDate::from_ymd_opt(2026, 4, 26).unwrap();
        assert!(backup_is_due(mon, Some(prev_sun)));
    }

    #[test]
    fn not_due_when_fulfilled() {
        let mon = local_dt(2026, 5, 4, 10, 0, 0);
        let this_sun = NaiveDate::from_ymd_opt(2026, 5, 3).unwrap();
        assert!(!backup_is_due(mon, Some(this_sun)));
    }
}
