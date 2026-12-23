//! One route in installed avionics and on the tablet.

use flightdeck_link::RouteWaypoint;
use sim_avionics_bay::RoutePoint;

use crate::efb_plan::EfbWorkspace;
use crate::esc_menu::HubCatalog;
use crate::flight::Flight;

/// The route both sides last had. Each may write a point its own way, so it is known apart
/// for either.
#[derive(Default)]
pub(super) struct RouteExchange {
    /// The set of avionics, by its number; a new one knows no route.
    unit: Option<u32>,
    avionics: Vec<RoutePoint>,
    tablet: Vec<RoutePoint>,
}

impl RouteExchange {
    /// Keeps one route in the avionics and on the tablet: the one that was changed goes to
    /// the other. Returns whether the tablet's changed.
    pub(super) fn share(
        &mut self,
        flight: &mut Flight,
        tablet: &mut EfbWorkspace,
        catalog: &HubCatalog,
    ) -> bool {
        let unit = flight.avionics_id().map(|id| id.number);
        let Some(avionics) = flight.avionics_mut() else {
            return false;
        };
        let (installed, on_tablet) = (avionics.route(), tablet_route(tablet));
        if self.unit != unit {
            self.unit = unit;
            // The tablet's route goes to them, unless only the avionics remember one.
            self.avionics.clone_from(&installed);
            self.tablet.clear();
            if on_tablet.is_empty() {
                self.avionics.clear();
            }
        }
        if installed != self.avionics {
            show_on_tablet(&installed, tablet, catalog);
            self.avionics = installed;
            self.tablet = tablet_route(tablet);
            return true;
        }
        if on_tablet != self.tablet {
            avionics.set_route(&on_tablet);
            self.avionics = avionics.route();
            self.tablet = on_tablet;
        }
        false
    }
}

fn tablet_route(tablet: &EfbWorkspace) -> Vec<RoutePoint> {
    let points = tablet.tokens.iter().map(|token| RoutePoint {
        ident: token.ident(),
        latitude_deg: token.lat_deg,
        longitude_deg: token.lon_deg,
    });
    points.collect()
}

fn show_on_tablet(route: &[RoutePoint], tablet: &mut EfbWorkspace, catalog: &HubCatalog) {
    if route.is_empty() {
        tablet.tokens.clear();
        tablet.selected_chip = None;
        tablet.progress = Default::default();
        return;
    }
    let points: Vec<RouteWaypoint> = route
        .iter()
        .map(|point| RouteWaypoint {
            ident: point.ident.clone(),
            latitude_deg: point.latitude_deg,
            longitude_deg: point.longitude_deg,
            has_coords: true,
            altitude_constraint: None,
        })
        .collect();
    let engaged = tablet.autopilot.is_engaged();
    tablet.apply_panel_route(&points, catalog, engaged);
}
