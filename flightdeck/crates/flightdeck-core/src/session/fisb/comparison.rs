//! Compare only known limits and UTC bounds. Neither source ranks the other.
use super::{FlightDeckSession, VerticalLimit};
use flightdeck_notam::{FusedNotam, NmsAltitudeDatum};
use std::collections::BTreeMap;

pub(super) type Comparisons = BTreeMap<String, bool>;
type Limit = (&'static str, i32);

struct Bounds {
    lower: Option<Limit>,
    upper: Option<Limit>,
    start: Option<i64>,
    end: Option<i64>,
}

fn limit(value: VerticalLimit) -> Limit {
    match (value.datum.tag(), value.value_ft) {
        ("agl", 0) | ("sfc", _) => ("sfc", 0),
        other => other,
    }
}

fn nms(datum: Option<NmsAltitudeDatum>, ft: Option<i32>) -> Option<Limit> {
    use NmsAltitudeDatum as D;
    Some(match datum? {
        D::Sfc => ("sfc", 0),
        D::Agl if ft == Some(0) => ("sfc", 0),
        D::Agl => ("agl", ft?),
        D::Msl => ("msl", ft?),
        D::Fl => ("fl", ft?),
        D::Unl => ("unl", 0),
        D::Unknown => return None,
    })
}

fn disagrees<T: Eq>(a: Option<T>, b: Option<T>) -> bool {
    a.zip(b).is_some_and(|(x, y)| x != y)
}

impl Bounds {
    fn from_fused(item: &FusedNotam) -> Self {
        Self {
            lower: nms(item.lower_altitude_datum, item.lower_ft),
            upper: nms(item.altitude_datum, item.upper_ft),
            start: Some(item.effective_start_utc_s).filter(|s| *s > 0),
            end: item.effective_end_utc_s,
        }
    }
    fn compatible(&self, b: &Self) -> bool {
        !disagrees(self.lower, b.lower)
            && !disagrees(self.upper, b.upper)
            && !disagrees(self.start, b.start)
            && !disagrees(self.end, b.end)
    }
}

fn unmatched(a: &[Bounds], b: &[Bounds]) -> bool {
    a.iter().any(|v| !b.iter().any(|w| v.compatible(w)))
}

impl FlightDeckSession {
    pub(super) fn comparisons(&self, now: i64) -> Comparisons {
        let mut out = Comparisons::new();
        let mut areas = None;
        let mut fused = None;
        for report in self.restrictions.reports.values().filter(|r| r.live(now)) {
            let Some(id) = report.fdc() else { continue };
            let differs = out.entry(id.to_owned()).or_default();
            if report.bands.is_empty() {
                continue;
            }
            let air: Vec<_> = report
                .visible(now)
                .map(|(_, b)| {
                    let (lower, upper) = b.limits();
                    Bounds {
                        lower: Some(limit(lower)),
                        upper: Some(limit(upper)),
                        start: b.start,
                        end: b.end,
                    }
                })
                .collect();
            let catalog = self.notam.tfr_catalog();
            let ground: Vec<_> = if catalog.lists(id) {
                areas
                    .get_or_insert_with(|| catalog.active_or_upcoming_areas(now))
                    .iter()
                    .filter(|a| a.fdc_id == id)
                    .map(|a| Bounds {
                        lower: Some(limit(a.lower)),
                        upper: Some(limit(a.upper)),
                        start: a.window_start,
                        end: a.window_end,
                    })
                    .collect()
            } else {
                fused
                    .get_or_insert_with(|| self.notam.fused_map(now))
                    .get(&format!("fdc:{id}"))
                    .map(Bounds::from_fused)
                    .into_iter()
                    .collect()
            };
            *differs |=
                !ground.is_empty() && (unmatched(&air, &ground) || unmatched(&ground, &air));
        }
        out
    }
}
