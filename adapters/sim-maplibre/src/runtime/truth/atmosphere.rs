//! Atmosphere slot packing and previous-frame reprojection matrix for `TruthSceneMap`.

use glam::{DMat3, DMat4};
use maplibre::headless::ViewSlotId;
use sim_geo::Geodetic;

use super::{TruthSceneMap, views::OtwSlotRecords};
use crate::{
    ConformalFrameStamp, SlotCameraRole,
    atmosphere::SlotAtmosphereFrame,
    clip_from_anchor_enu,
    pose::{sphere_enu_basis, unit_sphere_from_geodetic},
    usd_pass::sun_in_anchor_enu,
    water::moon_in_anchor_enu,
};

impl TruthSceneMap {
    /// Force fresh world and panel images after an interruption, with no cloud
    /// reprojection, checkerboard reconstruction or reflected history on that draw.
    pub fn invalidate_window_history(&mut self) {
        self.last_otw_stamp = None;
        self.panel_eye = None;
        self.prev_slot_stamps.remove(&self.otw_slot);
        self.prev_slot_stamps.remove(&self.sensor_slot);
        if let Some(right) = self.otw_right_slot {
            self.prev_slot_stamps.remove(&right);
        }
    }

    /// Whether this PC's graphics driver refused the cloud shaders. The views then show the
    /// weather without its clouds. Known once a view has been drawn.
    #[must_use]
    pub fn clouds_refused(&self) -> bool {
        crate::atmosphere::clouds_refused(&self.map.context().world)
    }

    pub(super) fn record_atmosphere_slot(
        &self,
        records: &mut OtwSlotRecords,
        slot: ViewSlotId,
        size: [u32; 2],
        stamp: ConformalFrameStamp,
        role: SlotCameraRole,
    ) {
        let (sun_enu, daylight) = sun_in_anchor_enu(&stamp, self.sun_ecef);
        let moon_enu = moon_in_anchor_enu(&stamp, self.moon_ecef);
        let previous = self.prev_slot_stamps.get(&slot);
        let prev_clip_from_curr_enu = prev_clip_from_curr(&stamp, previous);
        records.atmosphere_slots.insert(
            slot,
            SlotAtmosphereFrame {
                reset_history: previous.is_none(),
                reset_exposure: self.holds_display_only(slot) && !self.google_may_draw(),
                stamp,
                size_px: size,
                sun_enu,
                moon_enu,
                daylight,
                sun_visible_fraction: self.sun_visible_fraction,
                elapsed_s: records.elapsed_s,
                weather: self.atmosphere_weather,
                flight: self.weather,
                eye_in_cabin: is_inside(role),
                atmosphere_enabled: self.atmosphere_enabled,
                prev_clip_from_curr_enu,
            },
        );
    }
}

/// Whether the camera sits in the aircraft, so that what is close to it is the cabin.
const fn is_inside(role: SlotCameraRole) -> bool {
    !matches!(role, SlotCameraRole::BellyNadir | SlotCameraRole::External)
}

fn prev_clip_from_curr(curr: &ConformalFrameStamp, prev: Option<&ConformalFrameStamp>) -> DMat4 {
    let Some(prev) = prev else {
        return clip_from_anchor_enu(curr);
    };
    let r = curr.render_body.radius_meters;
    let curr_geo = Geodetic::from_degrees(
        curr.anchor.lat_deg,
        curr.anchor.lon_deg,
        curr.anchor.altitude_msl_m,
    );
    let prev_geo = Geodetic::from_degrees(
        prev.anchor.lat_deg,
        prev.anchor.lon_deg,
        prev.anchor.altitude_msl_m,
    );
    let curr_pos = unit_sphere_from_geodetic(&curr_geo) * (r + curr.anchor.altitude_msl_m);
    let prev_pos = unit_sphere_from_geodetic(&prev_geo) * (r + prev.anchor.altitude_msl_m);
    let [ce, cn, cu] = sphere_enu_basis(curr.anchor.lat_deg, curr.anchor.lon_deg);
    let [pe, pn, pu] = sphere_enu_basis(prev.anchor.lat_deg, prev.anchor.lon_deg);
    let curr_basis = DMat3::from_cols(ce, cn, cu);
    let prev_from_globe = DMat3::from_cols(pe, pn, pu).transpose();
    let rot = prev_from_globe * curr_basis;
    let shift = prev_from_globe * (curr_pos - prev_pos);
    let prev_enu_from_curr_enu = DMat4::from_translation(shift) * DMat4::from_mat3(rot);
    clip_from_anchor_enu(prev) * prev_enu_from_curr_enu
}
