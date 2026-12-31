//! TWGO report identity and calendar fields are independent of the APDU clock.
use super::FisBGraphicalAdvisory;
use time::{Date, Month, OffsetDateTime};

/// Location, report year and number together identify a report within a product.
#[derive(Clone, Debug, Default, Eq, Ord, PartialEq, PartialOrd)]
pub struct ReportKey {
    /// Encoded year. TFRs carry only the last digit.
    pub year: u8,
    /// Fourteen-bit report number.
    pub number: u16,
    /// Blank and absent locations share the empty string.
    pub location: String,
}

/// Product 8 categories determined by text.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NoticeKind {
    /// Flight restriction.
    Tfr,
    /// Local notice.
    Local,
    /// Non-TFR flight data centre notice.
    Fdc,
    /// Product unavailable.
    Outage,
    /// No text on this transmission.
    Renewal,
    /// Unrecognised notice.
    Other,
}

impl ReportKey {
    /// Archive and map identifier including nonblank location.
    #[must_use]
    pub fn id(&self, product: u16) -> String {
        let mut id = format!("fisb-{product}-{:02}-{}", self.year, self.number);
        if !self.location.is_empty() {
            id.push('-');
            id.push_str(&self.location);
        }
        id
    }

    /// Only these graphics can be provisionally displayed while awaiting text.
    #[must_use]
    pub fn provisional_tfr(&self) -> bool {
        self.location.is_empty() && (1..=9999).contains(&self.number)
    }

    /// Identify an active product 8 transmission.
    #[must_use]
    pub fn classify(&self, text: &str) -> NoticeKind {
        match text.split_whitespace().next() {
            Some("NOTAM-TFR") => NoticeKind::Tfr,
            Some("NOTAM-D") => NoticeKind::Local,
            Some("NOTAM-FDC") => NoticeKind::Fdc,
            Some(prefix)
                if prefix.starts_with("FIS-B") && (10000..=11999).contains(&self.number) =>
            {
                NoticeKind::Outage
            }
            None => NoticeKind::Renewal,
            _ => NoticeKind::Other,
        }
    }
}

impl FisBGraphicalAdvisory {
    /// Resolve a TFR against its report year once at reception. A report already
    /// issued cannot belong to a future year. Never roll a contradictory end forward.
    #[must_use]
    pub fn tfr_window(&self, utc: i64) -> (Option<i64>, Option<i64>) {
        let unknown = (None, None);
        let Ok(now) = OffsetDateTime::from_unix_timestamp(utc) else {
            return unknown;
        };
        let (a, b) = self.year_offsets;
        if utc <= 0 || self.key.year > 9 || a > 3 || b > 3 {
            return unknown;
        }
        let year = now.year() - (now.year() - i32::from(self.key.year)).rem_euclid(10);
        let stamp = |offset: u8, (m, d, h, min)| {
            Date::from_calendar_date(year + i32::from(offset), Month::try_from(m).ok()?, d)
                .ok()?
                .with_hms(h, min, 0)
                .ok()
                .map(|t| t.assume_utc().unix_timestamp())
        };
        let start = stamp(a, self.start_mdhm);
        let end = stamp(b, self.end_mdhm);
        if (self.start_mdhm != (0, 0, 0, 0) && start.is_none())
            || (self.end_mdhm != (0, 0, 0, 0) && end.is_none())
            || start.zip(end).is_some_and(|(s, e)| e <= s)
        {
            return unknown;
        }
        (start, end)
    }
}
