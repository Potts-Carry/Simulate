//! A committed hold belongs to a particular fix, separately from route metadata.
use flightdeck_ownship::RouteWaypoint;

/// Read-only annotation on a panel route.
#[derive(Clone, Debug, PartialEq)]
pub struct PanelHold {
    /// Named point, with coordinates only when supplied for this fix.
    pub fix: RouteWaypoint,
    /// Absent for unverified field combinations.
    pub details: Option<RightMinutes>,
}

/// Only the captured right-turn, timed pattern without an altitude.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RightMinutes {
    /// Inbound wire course, in degrees.
    pub inbound_deg: u16,
    /// Timed outbound leg in tenths of a minute.
    pub tenths: u8,
}

impl PanelHold {
    pub(super) fn parse(raw: &str, previous: Option<&RouteWaypoint>) -> Self {
        let name = raw.split(',').next().unwrap_or_default();
        let named = !name.is_empty()
            && name.len() <= 6
            && name
                .bytes()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit());
        let matched = previous.filter(|p| named && p.ident == name);
        let fix = matched.cloned().unwrap_or_else(|| RouteWaypoint {
            ident: if named {
                name.to_owned()
            } else {
                previous.map_or_else(String::new, |p| p.ident.clone())
            },
            has_coords: false,
            latitude_deg: 0.,
            longitude_deg: 0.,
            altitude_constraint: None,
        });
        let details = matched.and_then(|_| RightMinutes::parse(raw));
        Self { fix, details }
    }
}

impl RightMinutes {
    fn parse(raw: &str) -> Option<Self> {
        let fields = raw.split(',').collect::<Vec<_>>();
        let [_, "000", "AA0000", "000", "R", "000", course, length, "0"] = fields.as_slice() else {
            return None;
        };
        if course.len() != 4
            || !(1..=2).contains(&length.len())
            || !course
                .bytes()
                .chain(length.bytes())
                .all(|b| b.is_ascii_digit())
        {
            return None;
        }
        let inbound_deg = course.parse().ok()?;
        let tenths = length.parse().ok()?;
        (inbound_deg <= 360 && tenths > 0).then_some(Self {
            inbound_deg,
            tenths,
        })
    }
}
