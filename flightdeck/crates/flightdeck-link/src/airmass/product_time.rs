//! Resolve incomplete APDU clocks against civil UTC, independently of receipt age.
use crate::fisb::{FisBProductTime, twgo::FisBGraphicalAdvisory};
use time::{Date, Month, OffsetDateTime, Time};

type Stamp = (u8, u8, u8, u8);

#[derive(Clone, Copy)]
pub(super) struct ProductTime {
    header: FisBProductTime,
    start: Stamp,
    stop: Stamp,
    pub(super) issue_ms: Option<i64>,
    pub(super) validity: Option<(i64, i64)>,
}

impl super::AirmassCoordinator {
    pub(super) fn advisory_time(
        &mut self,
        header: FisBProductTime,
        gfx: &FisBGraphicalAdvisory,
        now: i64,
    ) -> ProductTime {
        if let Some(old) = self.fisb_times.get(&gfx.advisory_id)
            && (old.header, old.start, old.stop) == (header, gfx.start_mdhm, gfx.end_mdhm)
        {
            return *old;
        }
        let issue = resolve(header, now);
        let validity = validity(gfx.start_mdhm, gfx.end_mdhm, issue, now);
        let result = ProductTime {
            header,
            start: gfx.start_mdhm,
            stop: gfx.end_mdhm,
            issue_ms: issue.map(|v| v * 1000),
            validity,
        };
        // Keep the inferred date stable even when an hour-only header repeats the next day.
        if issue.is_some() {
            if self.fisb_times.len() >= 2048
                && let Some(key) = self
                    .fisb_times
                    .iter()
                    .min_by_key(|(_, t)| t.issue_ms)
                    .map(|(id, _)| id.clone())
            {
                self.fisb_times.remove(&key);
            }
            self.fisb_times.insert(gfx.advisory_id.clone(), result);
        }
        result
    }
}

pub(crate) fn resolve(header: FisBProductTime, now: i64) -> Option<i64> {
    if now <= 0 || (header.month.is_some() && header.day.is_none()) {
        return None;
    }
    let latest = OffsetDateTime::from_unix_timestamp(now.checked_add(300)?).ok()?;
    let time = Time::from_hms(header.hour, header.minute, header.second.unwrap_or(0)).ok()?;
    let mut date = latest.date();
    // At most one calendar cycle, including the preceding day for an hour-only clock.
    let days = match (header.month, header.day) {
        (Some(_), _) => 366,
        (_, Some(_)) => 62,
        _ => 1,
    };
    for _ in 0..=days {
        if header.month.is_none_or(|m| m == date.month() as u8)
            && header.day.is_none_or(|d| d == date.day())
        {
            let candidate = date.with_time(time).assume_utc();
            if candidate <= latest {
                return Some(candidate.unix_timestamp());
            }
        }
        date = date.previous_day()?;
    }
    None
}

pub(crate) fn closest((month, day, hour, minute): Stamp, anchor: i64) -> Option<i64> {
    let anchor_year = OffsetDateTime::from_unix_timestamp(anchor).ok()?.year();
    let month = Month::try_from(month).ok()?;
    let clock = Time::from_hms(hour, minute, 0).ok()?;
    (anchor_year - 1..=anchor_year + 1)
        .filter_map(|year| {
            let day = Date::from_calendar_date(year, month, day).ok()?;
            Some(day.with_time(clock).assume_utc().unix_timestamp())
        })
        .min_by_key(|v| v.abs_diff(anchor))
}

fn validity(start: Stamp, stop: Stamp, issue: Option<i64>, now: i64) -> Option<(i64, i64)> {
    if now <= 0 {
        return None;
    }
    let absent = (0, 0, 0, 0);
    let from = if start == absent {
        issue?
    } else {
        closest(start, issue.unwrap_or(now))?
    };
    let to = if stop == absent {
        from.checked_add(4 * 3600)?
    } else {
        closest(stop, from)?
    };
    (from < to).then_some((from * 1000, to * 1000))
}
