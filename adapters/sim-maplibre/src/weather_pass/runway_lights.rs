//! CPU-side `f64` camera-relative physical runway lighting & VGSI fixture emitter
//! feeding an instanced GPU vertex buffer in `WEATHER_WORLD_PASS`.

mod fixture;
mod layout;
mod profile;
pub(crate) use profile::LightProfile;
#[cfg(test)]
pub(super) mod tests;
mod vgsi;

use bytemuck::{Pod, Zeroable};
use glam::DVec3;
use sim_geo::Geodetic;
use sim_scenery::{LandingRunwayGeometry, RunwayLightGroupLevels};

use crate::{ConformalFrameStamp, pose::local_enu_from_geodetic};

/// Maximum horizontal distance from runway endpoints to emit light instances, metres (~22 NM).
const MAX_RUNWAY_LIGHT_RANGE_M: f64 = 40_000.0;

/// One visible runway/approach/VGSI light instance uploaded to the GPU.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Pod, Zeroable)]
pub(crate) struct GpuRunwayLight {
    /// Camera-relative ENU `[east, north, up]` (m) and physical lens radius in metres (`w`).
    pub(crate) pos_radius: [f32; 4],
    /// Linear RGB emission color and effective optical intensity (`w`, strictly `> 0.0`).
    pub(crate) color_intensity: [f32; 4],
    /// Across/along pitch (m), VGSI index from the inside, and VGSI inboard edge gap (m).
    pub(crate) spacing: [f32; 4],
}

impl GpuRunwayLight {
    /// Instanced vertex buffer layout bound at vertex slot `0` in `lights_*` pipelines.
    pub(crate) const fn vertex_layout() -> wgpu::VertexBufferLayout<'static> {
        const ATTRS: [wgpu::VertexAttribute; 3] =
            wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4];
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Self>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &ATTRS,
        }
    }
}

/// Per-view lamp set and runway tangent used for depth and angular pitch.
#[derive(Debug, Clone, Default)]
pub(crate) struct RunwayLights {
    /// Visible fixtures in physical coordinates, before display projection.
    pub(crate) instances: Vec<GpuRunwayLight>,
    /// Unit horizontal forward vector, grade, and permission to separate VGSI cues.
    pub(crate) axis: [f32; 4],
}

/// Camera-relative `f64` local ENU coordinate frame of one surveyed runway.
#[derive(Debug, Clone, Copy)]
pub(crate) struct RunwayEnuFrame<'a> {
    profile: Option<&'a LightProfile>,
    inverse_radius: f64,
    /// Physical pavement start in camera-relative ENU, metres.
    pub(crate) start_enu: DVec3,
    /// Landing threshold in camera-relative ENU, metres.
    pub(crate) thr_enu: DVec3,
    /// Opposite physical pavement end in camera-relative ENU, metres.
    pub(crate) far_enu: DVec3,
    /// Unit horizontal vector from threshold toward far end (rollout direction).
    pub(crate) fwd_h: DVec3,
    /// Unit horizontal vector to the pilot's right facing down the landing runway.
    pub(crate) right: DVec3,
    /// Unit horizontal vector facing the approaching aircraft (`-fwd_h`).
    pub(crate) approach_dir: DVec3,
    /// Full physical pavement length (`start` to `far_end`), metres.
    pub(crate) full_length_m: f64,
    /// Primary displaced threshold distance from `start`, metres.
    pub(crate) displaced_m: f64,
    /// Reciprocal displaced threshold distance inward from `far_end`, metres.
    pub(crate) reciprocal_displaced_m: f64,
    /// Usable landing length (`threshold` to `far_end`), metres.
    pub(crate) landing_length_m: f64,
    /// Runway pavement width, metres.
    pub(crate) width_m: f64,
    /// Half runway pavement width, metres.
    pub(crate) half_w: f64,
}

impl<'a> RunwayEnuFrame<'a> {
    /// Builds a camera-relative `f64` runway ENU frame from `stamp` and `rwy`.
    pub(crate) fn from_stamp(
        stamp: &ConformalFrameStamp,
        rwy: &LandingRunwayGeometry,
        profile: Option<&'a LightProfile>,
    ) -> Option<Self> {
        let start_geo = Geodetic::from_degrees(
            rwy.pavement_start.latitude_deg,
            rwy.pavement_start.longitude_deg,
            rwy.start_elevation_msl_m,
        );
        let thr_geo = Geodetic::from_degrees(
            rwy.threshold.latitude_deg,
            rwy.threshold.longitude_deg,
            rwy.threshold_elevation_msl_m,
        );
        let far_geo = Geodetic::from_degrees(
            rwy.far_end.latitude_deg,
            rwy.far_end.longitude_deg,
            rwy.far_elevation_msl_m,
        );
        let start_enu = local_enu_from_geodetic(stamp, &start_geo, 0.0)?;
        let thr_enu = local_enu_from_geodetic(stamp, &thr_geo, 0.0)?;
        let far_enu = local_enu_from_geodetic(stamp, &far_geo, 0.0)?;
        let mut frame = Self::from_enu_endpoints(start_enu, thr_enu, far_enu, rwy)?;
        frame.profile = profile.filter(|p| p.matches(rwy));
        frame.inverse_radius = stamp.render_body.radius_meters.recip();
        Some(frame)
    }

    /// Builds a frame directly from camera-relative ENU endpoints (used by runtime and tests).
    pub(crate) fn from_enu_endpoints(
        start_enu: DVec3,
        thr_enu: DVec3,
        far_enu: DVec3,
        rwy: &LandingRunwayGeometry,
    ) -> Option<Self> {
        let chord = far_enu - start_enu;
        let horiz = DVec3::new(chord.x, chord.y, 0.0);
        let horiz_len = horiz.length();
        if horiz_len < 50.0 {
            return None;
        }
        let fwd_h = horiz / horiz_len;
        let right = DVec3::new(fwd_h.y, -fwd_h.x, 0.0);
        let width_m = rwy.width_m.clamp(12.0, 90.0);
        Some(Self {
            profile: None,
            inverse_radius: 0.0,
            start_enu,
            thr_enu,
            far_enu,
            fwd_h,
            right,
            approach_dir: -fwd_h,
            full_length_m: rwy.full_length_m.max(horiz_len),
            displaced_m: rwy.displaced_threshold_m.clamp(0.0, horiz_len * 0.5),
            reciprocal_displaced_m: rwy.reciprocal_displaced_m.clamp(0.0, horiz_len * 0.5),
            landing_length_m: rwy.landing_length_m.max(100.0),
            width_m,
            half_w: width_m * 0.5,
        })
    }

    /// Camera-relative ENU point at longitudinal distance `s_from_start_m` from `pavement_start`,
    /// lateral offset `right_m` (+right of centerline), and vertical lift `lift_m` above pavement.
    #[must_use]
    pub(crate) fn point_from_start(&self, s_from_start_m: f64, right_m: f64, lift_m: f64) -> DVec3 {
        let z = self.station_height_m(s_from_start_m) + lift_m;
        let xy = DVec3::new(self.start_enu.x, self.start_enu.y, 0.0)
            + self.fwd_h * s_from_start_m
            + self.right * right_m;
        DVec3::new(xy.x, xy.y, z)
    }

    /// Camera-relative ENU point at longitudinal distance `s_from_thr_m` past landing `threshold`
    /// (negative values extend upstream into the approach zone).
    #[must_use]
    pub(crate) fn point_from_threshold(
        &self,
        s_from_thr_m: f64,
        right_m: f64,
        lift_m: f64,
    ) -> DVec3 {
        let s = self.displaced_m + s_from_thr_m;
        let z = self.station_height_m(s) + lift_m;
        let xy = DVec3::new(self.thr_enu.x, self.thr_enu.y, 0.0)
            + self.fwd_h * s_from_thr_m
            + self.right * right_m;
        DVec3::new(xy.x, xy.y, z)
    }

    fn station_height_m(&self, s: f64) -> f64 {
        let t = (s / self.full_length_m).clamp(0.0, 1.0);
        let chord = self.start_enu.z + (self.far_enu.z - self.start_enu.z) * t;
        // The spherical surface bows above the end-to-end chord by more than
        // the 14 cm inset lift on long runways. Continue level upstream.
        let sag = if s < 0.0 {
            -s * (self.start_enu.dot(self.fwd_h) + 0.5 * s)
        } else {
            0.5 * s * (self.full_length_m - s)
        };
        chord + sag * self.inverse_radius + self.profile.map_or(0.0, |p| p.offset_m(s))
    }

    /// Camera-relative runway midpoint ENU, metres.
    #[must_use]
    pub(crate) fn midpoint_enu(&self) -> [f32; 3] {
        let mid = 0.5 * (self.start_enu + self.far_enu);
        [mid.x as f32, mid.y as f32, mid.z as f32]
    }
}

/// Emits all currently visible GPU light instances for `rwy` from `stamp`'s camera viewpoint.
/// Returns `None` when no light group is active or the runway lies beyond visual range.
pub(crate) fn emit_runway_lights(
    stamp: &ConformalFrameStamp,
    rwy: &LandingRunwayGeometry,
    levels: RunwayLightGroupLevels,
    sim_time_s: f64,
    night_factor: f64,
    profile: Option<&LightProfile>,
) -> Option<(RunwayLights, [f32; 3])> {
    if !levels.is_any_active() {
        return None;
    }
    let frame = RunwayEnuFrame::from_stamp(stamp, rwy, profile)?;
    if frame.thr_enu.length() > MAX_RUNWAY_LIGHT_RANGE_M
        && frame.far_enu.length() > MAX_RUNWAY_LIGHT_RANGE_M
    {
        return None;
    }
    let lights = emit_runway_lights_in_frame(&frame, rwy, levels, sim_time_s, night_factor);
    let grade = (frame.far_enu.z - frame.start_enu.z) / frame.full_length_m;
    let axis = [
        frame.fwd_h.x as f32,
        frame.fwd_h.y as f32,
        grade as f32,
        0.0,
    ];
    Some((
        RunwayLights {
            instances: lights,
            axis,
        },
        frame.midpoint_enu(),
    ))
}

/// Pure `f64` emitter operating on an already-constructed [`RunwayEnuFrame`].
pub(crate) fn emit_runway_lights_in_frame(
    frame: &RunwayEnuFrame,
    rwy: &LandingRunwayGeometry,
    levels: RunwayLightGroupLevels,
    sim_time_s: f64,
    night_factor: f64,
) -> Vec<GpuRunwayLight> {
    if !levels.is_any_active() {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(256);
    if levels.edge > 0.0 && rwy.is_lighted() {
        layout::emit_edge_lights(frame, rwy, f64::from(levels.edge), &mut out);
        layout::emit_threshold_and_end_bars(
            frame,
            rwy.edge_lights,
            f64::from(levels.edge),
            &mut out,
        );
    }
    if levels.centerline > 0.0 && rwy.has_centerline_lights {
        layout::emit_centerline_lights(frame, f64::from(levels.centerline), &mut out);
    }
    if levels.tdz > 0.0 && rwy.has_tdz_lights {
        layout::emit_tdz_lights(frame, f64::from(levels.tdz), &mut out);
    }
    if (levels.approach_steady > 0.0 || levels.approach_flasher > 0.0)
        && rwy.approach_lights.is_present()
    {
        layout::emit_approach_lights(
            frame,
            rwy.approach_lights,
            f64::from(levels.approach_steady),
            f64::from(levels.approach_flasher),
            sim_time_s,
            &mut out,
        );
    }
    if levels.reil > 0.0 && rwy.has_reil {
        layout::emit_reil(frame, true, f64::from(levels.reil), sim_time_s, &mut out);
    }
    if levels.reciprocal_reil > 0.0 && rwy.reciprocal_has_reil {
        layout::emit_reil(
            frame,
            false,
            f64::from(levels.reciprocal_reil),
            sim_time_s,
            &mut out,
        );
    }
    if levels.vgsi > 0.0 && rwy.vgsi.is_present() {
        vgsi::emit_primary_vgsi(
            frame,
            rwy,
            f64::from(levels.vgsi),
            sim_time_s,
            night_factor,
            &mut out,
        );
    }
    if levels.reciprocal_vgsi > 0.0 && rwy.reciprocal_vgsi.is_present() {
        vgsi::emit_reciprocal_vgsi(
            frame,
            rwy,
            f64::from(levels.reciprocal_vgsi),
            sim_time_s,
            night_factor,
            &mut out,
        );
    }
    out
}

/// Smooth Hermite interpolation clamped to `[0, 1]`.
pub(crate) fn smoothstep(edge0: f64, edge1: f64, x: f64) -> f64 {
    let span = edge1 - edge0;
    if span.abs() <= 1e-12 {
        return if x >= edge1 { 1.0 } else { 0.0 };
    }
    let t = ((x - edge0) / span).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
