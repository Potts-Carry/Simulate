//! The ramp check determines which reference the panel uses for :H: field 7.

pub(super) const HOLD_REFERENCE: Reference = Reference::Unknown;

#[derive(Clone, Copy)]
#[allow(
    dead_code,
    reason = "Both resolved alternatives are exercised by ramp-policy tests"
)]
pub(super) enum Reference {
    Unknown,
    True,
    Magnetic,
}

pub(super) struct Resolved {
    pub(super) draw: Option<f64>,
    pub(super) entries: Option<(f64, Option<f64>)>,
}

impl Reference {
    pub(super) fn resolve(self, wire: f64, east: Option<f64>) -> Resolved {
        let magnetic = east
            .filter(|v| v.is_finite())
            .map(|v| (wire + v).rem_euclid(360.));
        let single = |course: Option<f64>| Resolved {
            draw: course,
            entries: course.map(|c| (c, None)),
        };
        match self {
            Self::True => single(Some(wire)),
            Self::Magnetic => single(magnetic),
            Self::Unknown => Resolved {
                // Keep the wire orientation stable within the drawing tolerance.
                draw: magnetic
                    .filter(|m| ((m - wire + 180.).rem_euclid(360.) - 180.).abs() <= 3.)
                    .map(|_| wire),
                entries: magnetic.map(|m| (wire, Some(m))),
            },
        }
    }
}
