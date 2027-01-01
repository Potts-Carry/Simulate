//! Compute a receiver snapshot on request, independent of the frame renderer.
use super::{FlightDeckSession, NoticeKind};
use serde::Serialize;
use std::collections::BTreeSet;

const PRODUCTS: &[(u16, &str)] = &[
    (8, "NOTAM / TFR"),
    (11, "AIRMET"),
    (12, "SIGMET"),
    (13, "SUA"),
    (14, "G-AIRMET"),
    (15, "CWA"),
    (63, "Regional radar"),
    (64, "National radar"),
    (70, "Icing"),
    (71, "Icing"),
    (84, "Cloud tops"),
    (90, "Turbulence"),
    (91, "Turbulence"),
    (103, "Lightning"),
    (413, "Weather text"),
];

#[derive(Serialize)]
struct Snapshot {
    products: Vec<Row>,
    errors: Vec<String>,
    notices: Vec<String>,
}

#[derive(Serialize)]
struct Row {
    id: u16,
    label: String,
    count: u64,
    age_s: Option<i64>,
    detail: String,
    reasons: Vec<String>,
}

impl FlightDeckSession {
    /// Current FIS-B APDU inventory, incomplete files, reception errors and unexpired reports.
    #[must_use]
    pub fn fisb_status(&self, now: i64) -> impl Serialize + use<> {
        let ids = PRODUCTS
            .iter()
            .map(|(id, _)| *id)
            .chain(self.fisb.reception().keys().copied())
            .collect::<BTreeSet<_>>();
        let compare = self.comparisons(now);
        Snapshot {
            products: ids
                .into_iter()
                .map(|id| self.product_row(id, now))
                .collect(),
            errors: self
                .fisb
                .errors()
                .iter()
                .map(|(why, n)| format!("{why} · {n}"))
                .collect(),
            notices: self
                .restrictions
                .reports
                .iter()
                .filter_map(|(key, r)| {
                    if r.live(now) {
                        return Some(r.summary(&key.id(8), now, &compare));
                    }
                    if r.kind == Some(NoticeKind::Outage) && r.age(now).is_some_and(|s| s < 1200) {
                        return r.text.current().cloned();
                    }
                    None
                })
                .chain(
                    self.fisb
                        .information()
                        .iter()
                        .map(|(name, count)| format!("{name} {count}")),
                )
                .collect(),
        }
    }

    fn product_row(&self, id: u16, now: i64) -> Row {
        let label = PRODUCTS
            .iter()
            .find(|(i, _)| *i == id)
            .map_or("Product", |(_, name)| *name);
        let mut row = Row {
            id,
            label: format!("{label} {id}"),
            count: 0,
            age_s: None,
            detail: "not seen".into(),
            reasons: Vec::new(),
        };
        if let Some(seen) = self.fisb.reception().get(&id) {
            row.count = seen.count;
            row.age_s = seen
                .issue
                .and_then(|t| now.checked_sub(t))
                .filter(|s| *s >= 0);
            let age = match row.age_s {
                Some(s) if s < 60 => format!("{s} s"),
                Some(s) => format!("{} min", s / 60),
                None => "unknown".into(),
            };
            let radar = if matches!(id, 63 | 64) {
                " · not shown"
            } else {
                ""
            };
            row.detail = format!("received {} · age {age}{radar}", seen.count);
            if id == 8 {
                for (kind, n) in [
                    ("NOTAM-D", self.restrictions.local),
                    ("NOTAM-FDC", self.restrictions.fdc),
                ] {
                    if n > 0 {
                        row.detail.push_str(&format!(" · {kind} {n}"));
                    }
                }
            }
            for (reason, n) in &seen.reasons {
                row.reasons.push(format!("{reason} · {n}"));
            }
            let pending = self.fisb.pending(id);
            if pending > 0 {
                row.reasons.push(format!("Incomplete files · {pending}"));
            }
        }
        row
    }
}
