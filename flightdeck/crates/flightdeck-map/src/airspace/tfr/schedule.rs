//! Area-specific FAA UTC schedules, including restrictions that run across midnight.

use super::xml::{child, field};
use roxmltree::Node;
use serde::{Deserialize, Serialize};
use time::{Date, Month, OffsetDateTime};

const DAY: i64 = 86_400;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub(super) struct Window {
    pub start: i64,
    pub end: Option<i64>,
}

impl Window {
    fn intersect(self, other: Self) -> Option<Self> {
        let start = self.start.max(other.start);
        let end = self.end.into_iter().chain(other.end).min();
        end.is_none_or(|until| until > start)
            .then_some(Self { start, end })
    }

    pub fn active(self, now: i64) -> bool {
        self.start <= now && self.end.is_none_or(|until| now < until)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Schedule {
    bounds: Window,
    daily: Option<Daily>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Daily {
    weekdays: u8,
    start: i64,
    duration: i64,
}

impl Schedule {
    pub fn next(&self, now: i64) -> Option<Window> {
        if self.bounds.end.is_some_and(|until| now >= until) {
            return None;
        }
        let Some(daily) = &self.daily else {
            return Some(self.bounds);
        };
        let today = now.max(self.bounds.start).div_euclid(DAY);
        // Yesterday can own an in-progress night shift. A full week finds the next start.
        for day in (today - 1)..=(today + 7) {
            let midnight = day.checked_mul(DAY)?;
            let weekday = OffsetDateTime::from_unix_timestamp(midnight)
                .ok()?
                .weekday();
            if daily.weekdays & (1 << weekday.number_days_from_monday()) == 0 {
                continue;
            }
            let start = midnight + daily.start;
            let end = Some(start + daily.duration);
            if let Some(window) = self.bounds.intersect(Window { start, end })
                && window.end.is_some_and(|until| until > now)
            {
                return Some(window);
            }
        }
        None
    }
}

pub(super) fn schedules(notice: Node<'_, '_>, area: Node<'_, '_>) -> Option<Vec<Schedule>> {
    let parent = bounds(notice, usns_bounds(notice))?;
    let groups: Vec<_> = area
        .children()
        .filter(|n| n.has_tag_name("ScheduleGroup"))
        .collect();
    if groups.is_empty() {
        return (!flag(area, "isScheduledTfrArea")? && !flag(notice, "codeDailyOper")?).then_some(
            vec![Schedule {
                bounds: parent,
                daily: None,
            }],
        );
    }
    groups
        .into_iter()
        .map(|group| {
            let limits = bounds(group, Some(parent))?.intersect(parent)?;
            let daily = if flag(group, "isTimeSeparate")? {
                Some(recurrence(area, group)?)
            } else if flag(area, "isScheduledTfrArea")? || flag(notice, "codeDailyOper")? {
                return None;
            } else {
                None
            };
            Some(Schedule {
                bounds: limits,
                daily,
            })
        })
        .collect()
}

fn flag(node: Node<'_, '_>, key: &str) -> Option<bool> {
    match field(node, key) {
        None | Some("false" | "FALSE") => Some(false),
        Some("true" | "TRUE") => Some(true),
        _ => None,
    }
}

fn recurrence(area: Node<'_, '_>, group: Node<'_, '_>) -> Option<Daily> {
    let mut weekdays = 0_u8;
    for day in area.children().filter(|n| n.has_tag_name("dayCode")) {
        weekdays |= match day.text()?.trim() {
            "Daily" => 127,
            "Monday" => 1,
            "Tuesday" => 2,
            "Wednesday" => 4,
            "Thursday" => 8,
            "Friday" => 16,
            "Saturday" => 32,
            "Sunday" => 64,
            _ => return None,
        };
    }
    let start = timestamp(field(group, "startTime")?)?.rem_euclid(DAY);
    let end = timestamp(field(group, "endTime")?)?.rem_euclid(DAY);
    let duration = (end - start).rem_euclid(DAY);
    (weekdays != 0 && duration > 0).then_some(Daily {
        weekdays,
        start,
        duration,
    })
}

fn bounds(node: Node<'_, '_>, fallback: Option<Window>) -> Option<Window> {
    let start = match field(node, "dateEffective") {
        Some(value) => timestamp(value)?,
        None => fallback?.start,
    };
    let end = match field(node, "dateExpire") {
        Some(value) => Some(timestamp(value)?),
        None => fallback?.end,
    };
    end.is_none_or(|until| until > start)
        .then_some(Window { start, end })
}

// The XNOTAM dates are UTC. codeTimeZone describes the local text rendition.
fn timestamp(value: &str) -> Option<i64> {
    let raw = value.strip_suffix('Z').unwrap_or(value);
    if raw.len() != 19 || raw.get(10..11) != Some("T") {
        return None;
    }
    let mut fields = raw.split(['-', 'T', ':']);
    epoch(
        fields.next()?.parse().ok()?,
        fields.next()?.parse().ok()?,
        fields.next()?.parse().ok()?,
        fields.next()?.parse().ok()?,
        fields.next()?.parse().ok()?,
        fields.next()?.parse().ok()?,
    )
    .filter(|_| fields.next().is_none())
}

fn epoch(year: i32, month: u8, day: u8, hour: u8, minute: u8, second: u8) -> Option<i64> {
    let date = Date::from_calendar_date(year, Month::try_from(month).ok()?, day).ok()?;
    Some(
        date.with_hms(hour, minute, second)
            .ok()?
            .assume_utc()
            .unix_timestamp(),
    )
}

fn usns_time(value: &str) -> Option<i64> {
    if value.len() != 10 || !value.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    epoch(
        2000 + value.get(..2)?.parse::<i32>().ok()?,
        value.get(2..4)?.parse().ok()?,
        value.get(4..6)?.parse().ok()?,
        value.get(6..8)?.parse().ok()?,
        value.get(8..)?.parse().ok()?,
        0,
    )
}

fn usns_bounds(notice: Node<'_, '_>) -> Option<Window> {
    let text = field(notice, "txtDescrUSNS")?;
    // The final validity pair precedes an optional multipart footer. Avoid interpreting
    // numbers in the body (coordinates, phone numbers, local operating hours) as dates.
    let body = text.rsplit_once("END PART ").map_or(text, |(body, _)| body);
    if let Some((start, end)) = body.split_ascii_whitespace().next_back()?.split_once('-')
        && let Some(start) = usns_time(start)
    {
        let end = if end == "PERM" {
            None
        } else {
            Some(usns_time(end)?)
        };
        return Some(Window { start, end });
    }
    if text.contains("EFFECTIVE IMMEDIATELY UNTIL FURTHER NOTICE") {
        let start = timestamp(field(child(notice, "NotUid")?, "dateIssued")?)?;
        return Some(Window { start, end: None });
    }
    None
}
