//! The panel can select a held fix. Only sequencing beyond it is inhibited.
use super::{Cache, FlightDeckSession, PanelGuidance, Point, RouteWaypoint, TelemetrySourceMode};

const FRESH_MS: u64 = 15_000;

impl FlightDeckSession {
    pub(in crate::session) fn obs_selected(&self) -> bool {
        self.source_mode != TelemetrySourceMode::KmlReplay
            && self.planet.is_earth_wgs84()
            && matches!(
                self.panel_state.route.panel_guidance,
                PanelGuidance::Obs { .. }
            )
    }

    pub(in crate::session::panel) fn pause_at(&self, now: u64, efb: &RouteWaypoint) -> bool {
        self.guidance_cache.borrow_mut().pause(self, now, Some(efb))
    }
}

impl Cache {
    pub(super) fn pause(
        &mut self,
        session: &FlightDeckSession,
        now: u64,
        efb: Option<&RouteWaypoint>,
    ) -> bool {
        if session.source_mode == TelemetrySourceMode::KmlReplay || !session.planet.is_earth_wgs84()
        {
            return false;
        }
        self.now = self.now.max(now);
        let (active, held) = session.connext.guidance_times();
        let fresh = |time: Option<u64>| time.is_some_and(|t| self.now.saturating_sub(t) < FRESH_MS);
        let target = match &session.panel_state.route.panel_guidance {
            PanelGuidance::Obs { .. } if fresh(active) => return true,
            PanelGuidance::Leg { to, .. } | PanelGuidance::DirectTo { to, .. } if fresh(active) => {
                Some(to)
            }
            _ => efb,
        };
        let (Some(target), Some(hold)) = (target, session.connext.panel_hold()) else {
            return false;
        };
        if !session.connext.hold_confirmed()
            || !fresh(held)
            || !target.ident.eq_ignore_ascii_case(&hold.fix.ident)
            || target.ident.is_empty()
        {
            return false;
        }
        if !target.has_coords || !hold.fix.has_coords {
            return true;
        }
        let key = (Point::at(target), Point::at(&hold.fix));
        if let Some((prior, result)) = self.target_match
            && prior == key
        {
            return result;
        }
        let result = hold
            .fix
            .distance_nm(target.latitude_deg, target.longitude_deg)
            .is_some_and(|d| d <= 0.15);
        self.target_match = Some((key, result));
        result
    }
}
