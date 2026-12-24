//! Per-eye world anchoring and packing for volumetric clouds and projected shadows.

use bytemuck::{Pod, Zeroable};
use glam::{DVec3, Vec2};

mod sampling;

use super::{
    AtmosphereQuality, SlotAtmosphereFrame,
    cumulus::{CumulusRows, CumulusTable, CumulusVolume, Lookout},
};
use crate::pose::sphere_enu_basis;

// Use the extra budget on small High views to resolve billows. At full HD
// this reaches the previous half-resolution budget. Compact stays at half.
pub(super) fn cloud_resolution(size: [u32; 2], quality: AtmosphereQuality) -> [u32; 2] {
    let [w, h] = size;
    let scale = match quality {
        AtmosphereQuality::Compact => 0.5,
        AtmosphereQuality::High => (960.0 / w.max(h) as f32).clamp(0.5, 2.0 / 3.0),
    };
    size.map(|n| ((n as f32 * scale).round() as u32).max(1))
}

/// Frames of shifted rays build up a sharper picture than any one of them. Keep it at
/// the resolution of the view, up to full HD. Compact views keep what they trace.
pub(super) fn history_resolution(size: [u32; 2], quality: AtmosphereQuality) -> [u32; 2] {
    let [w, h] = size;
    let longest = w.max(h).max(1);
    if quality == AtmosphereQuality::Compact || longest > 2 * HISTORY_EDGE_PX {
        return cloud_resolution(size, quality);
    }
    let scale = (HISTORY_EDGE_PX as f32 / longest as f32).min(1.0);
    size.map(|n| ((n as f32 * scale).round() as u32).max(1))
}

/// Longest edge of the accumulated cloud picture.
const HISTORY_EDGE_PX: u32 = 1_920;

/// All noise periods divide this distance. Wrap the absolute origin in f64 so a
/// moving camera keeps sub-metre detail, including across the antimeridian.
const PERIOD_M: f64 = 65_536.0;

#[derive(Clone, Copy, Default, Pod, Zeroable)]
#[repr(C)]
struct CellGpu {
    position: [f32; 4],
    radii: [f32; 4],
    flow: [f32; 4],
}

#[derive(Clone, Copy, Default, Pod, Zeroable)]
#[repr(C)]
pub(super) struct CloudFieldGpu {
    origin: [f32; 4],
    east: [f32; 4],
    north: [f32; 4],
    up: [f32; 4],
    state: [f32; 4],
    decks: [[f32; 4]; 4],
    cyclone: [f32; 4],
    vortex: [f32; 4],
    cyclone_flow: [f32; 4],
    cells: [CellGpu; 2],
    sampling: [u32; 4],
    extinction: [f32; 4],
    eye_cloud: [f32; 4],
    cumulus: CumulusRows,
}

/// Shapes that can be compiled out of the general cloud march.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum MarchMode {
    #[default]
    General,
    Stratiform,
    Cumuliform,
    Cyclone,
}

#[derive(Clone, Copy, Default)]
pub(super) struct History {
    eye: DVec3,
    sun: DVec3,
    quality: AtmosphereQuality,
    elapsed_s: f32,
    history_frames: u32,
    pub(super) march_mode: MarchMode,
    decks: [[f32; 4]; 4],
    // Positions are body-fixed. Movement of the observer must not be
    // mistaken for a new storm when comparing two eye-relative frames.
    centers: [DVec3; 3],
    vortex: [f32; 4],
    extinction: [f32; 4],
    eye_cloud: [f32; 4],
    cyclone_radius_m: f32,
    cirrus: f32,
    cirrus_range: [f32; 2],
    wind: Vec2,
}

impl History {
    fn compatible(&self, prev: &Self) -> bool {
        self.eye.distance_squared(prev.eye) < 1_000.0 * 1_000.0
            && self.sun.dot(prev.sun) > 0.999
            && self.quality == prev.quality
            && (0.0..=1.0).contains(&(self.elapsed_s - prev.elapsed_s))
            && self.cyclone_radius_m == prev.cyclone_radius_m
            && self.vortex == prev.vortex
            && self.eye_cloud == prev.eye_cloud
            && self
                .centers
                .iter()
                .zip(prev.centers)
                .all(|(a, b)| a.distance_squared(b) < 250.0 * 250.0)
            && self.wind.distance(prev.wind) < 3.0
            && self.cirrus_range == prev.cirrus_range
            && (self.cirrus - prev.cirrus).abs() < 0.08
            && self.matches_decks(prev)
            && prev.matches_decks(self)
    }

    // A trace of stratus can sort below an existing cumulus layer. A
    // change in slot alone must not invalidate that entire sky. Check
    // both directions so removing a substantial layer still clears it.
    fn matches_decks(&self, other: &Self) -> bool {
        const COVER_TOLERANCE: f32 = 0.08;
        let mut candidates = other.decks.into_iter().zip(other.extinction);
        for ([cover, base, top, kind], peak) in self.decks.into_iter().zip(self.extinction) {
            if cover < COVER_TOLERANCE {
                continue;
            }
            if !candidates.any(|([c, b, t, k], p)| {
                k == kind
                    && (cover - c).abs() < COVER_TOLERANCE
                    && (base - b).abs() < 80.0
                    && (top - t).abs() < 100.0
                    && (peak - p).abs() <= 0.15 * peak.max(p)
            }) {
                return false;
            }
        }
        true
    }
}

// The weather gives one water content for a whole layer. A parcel rising through it condenses
// about 2 g/m³ for every kilometre and keeps some 40% of that once dry air has mixed in, so
// deep cumulus is far denser at its tops than a flat layer. Kunkel (1984) turns water
// content into extinction.
fn updraft_extinction(depth_m: f32) -> f32 {
    let water_g_m3 = 0.4 * 2.0 * 0.001 * depth_m.clamp(0.0, 3_000.0);
    0.1447 * water_g_m3.powf(0.88)
}

// A deck with geometry only keeps nominal extinction. Bound the shortest
// resolved mean free path to 10 m in dense mixed-phase cores.
fn peak_extinction(per_m: f32) -> f32 {
    if per_m.is_finite() && per_m > 0.0 {
        per_m.min(0.10)
    } else {
        0.025
    }
}

impl CloudFieldGpu {
    /// Returns the packed field and whether the previous accumulation can be reprojected.
    pub(super) fn prepare(
        frame: &SlotAtmosphereFrame,
        history: &mut Option<History>,
        cloud_px: [u32; 2],
    ) -> (Self, bool) {
        let anchor = &frame.stamp.anchor;
        let [east, north, up] = sphere_enu_basis(anchor.lat_deg, anchor.lon_deg);
        let radius = frame.stamp.render_body.radius_meters;
        let origin = up * radius;
        let mut data = Self::default();
        let decks = data.pack_layers(frame);
        let cells = data.pack_storms(frame);
        let w = frame.weather.sanitized();
        let tc = frame.flight.hurricane;
        let has_clouds = frame.atmosphere_enabled
            && (decks > 0 || cells > 0 || tc.active || w.cirrus_cover > 0.0);
        let center = |[e, n, r, _]: [f32; 4]| {
            if r > 0.0 {
                origin + east * f64::from(e) + north * f64::from(n)
            } else {
                DVec3::ZERO
            }
        };
        let [a, b] = data.cells.map(|c| {
            let [e, n, _, top] = c.position;
            center([e, n, top, 0.0])
        });
        let [_, _, base, top] = data.state;
        let mut current = History {
            eye: origin + up * anchor.altitude_msl_m,
            sun: frame.sun_enu,
            quality: w.quality,
            elapsed_s: frame.elapsed_s,
            history_frames: 0,
            march_mode: data.march_mode(decks, cells, tc.active),
            decks: data.decks,
            extinction: data.extinction,
            cyclone_radius_m: if tc.active { tc.eyewall_radius_m } else { 0.0 },
            centers: [center(data.cyclone), a, b],
            vortex: data.vortex,
            eye_cloud: data.eye_cloud,
            cirrus: w.cirrus_cover,
            cirrus_range: [base, top],
            wind: Vec2::from_angle(w.wind_from_deg.to_radians()) * w.wind_speed_m_s,
        };
        let prev = history.filter(|p| has_clouds && !frame.reset_history && current.compatible(p));
        let motion = if prev.is_some() {
            let curr = crate::clip_from_anchor_enu(&frame.stamp);
            sampling::screen_motion(frame.prev_clip_from_curr_enu * curr.inverse(), cloud_px)
        } else {
            f64::INFINITY
        };
        let prev = prev.filter(|_| motion < 64.0);
        let dt = if let Some(last) = prev {
            current.history_frames = last.history_frames.wrapping_add(1);
            current.elapsed_s - last.elapsed_s
        } else {
            0.0
        };
        *history = has_clouds.then_some(current);
        let wrapped = origin.rem_euclid(DVec3::splat(PERIOD_M));
        // Bound rounding in the floating-point sample rotations. A period
        // boundary must not restart the temporal filter or checkerboard parity.
        let phase = current.history_frames % 4096;
        data.origin = wrapped.as_vec3().extend(phase as f32).to_array();
        data.east = east.as_vec3().extend(decks as f32).to_array();
        data.north = north.as_vec3().extend(cells as f32).to_array();
        data.up = up.as_vec3().extend(f32::from(has_clouds)).to_array();
        data.state = [dt, f32::from(frame.flight.precip_kind > 0), base, top];
        let flash = w.lightning_intensity > 0.0
            || data
                .cells
                .iter()
                .any(|cell| matches!(cell.radii, [_, _, _, glow] if glow > 0.0));
        data.sampling = sampling::pattern(cloud_px, current.history_frames, motion, dt, flash);
        (data, prev.is_some())
    }

    /// Finds the simulated clouds around the viewer in the air that the wind carries along.
    pub(super) fn place_cumulus(
        &mut self,
        frame: &SlotAtmosphereFrame,
        queue: &wgpu::Queue,
        volume: &CumulusVolume,
        table: &mut CumulusTable,
    ) {
        let anchor = &frame.stamp.anchor;
        let basis = sphere_enu_basis(anchor.lat_deg, anchor.lon_deg);
        let [east, north, up] = basis;
        let planet_m = frame.stamp.render_body.radius_meters;
        let w = frame.weather.sanitized();
        let (sin, cos) = f64::from(w.wind_from_deg).to_radians().sin_cos();
        let run_m = f64::from(w.wind_speed_m_s) * f64::from(frame.elapsed_s);
        let lookout = Lookout {
            centre: up * planet_m + (east * sin + north * cos) * run_m,
            basis,
            planet_m,
        };
        self.cumulus = table.follow(queue, volume, &lookout, &self.decks);
    }

    // Cirrus has a separate integrator. Only specialize a cyclone when
    // its own eyewall and inversion are the sole remaining volumes.
    fn march_mode(&self, decks: u32, cells: u32, cyclone: bool) -> MarchMode {
        let [[_, _, _, kind], ..] = self.decks;
        match (decks, cells, cyclone, kind) {
            (0, 0, true, _) => MarchMode::Cyclone,
            (1, 0, false, 0.0) => MarchMode::Stratiform,
            (1, 0, false, 1.0) => MarchMode::Cumuliform,
            _ => MarchMode::General,
        }
    }

    fn pack_layers(&mut self, frame: &SlotAtmosphereFrame) -> u32 {
        let w = frame.weather.sanitized();
        self.state = [0.0, 0.0, 8_800.0, 10_600.0];
        let mut count = 0_u32;
        let mut slots = self.decks.iter_mut().zip(&mut self.extinction);
        for c in frame
            .flight
            .clouds
            .iter()
            .take(frame.flight.cloud_count as usize)
        {
            if !c.coverage.is_finite()
                || !c.base_m.is_finite()
                || !c.top_m.is_finite()
                || c.coverage <= 0.0
                || c.top_m <= c.base_m
            {
                continue;
            }
            if c.kind == 3 {
                self.state = [0.0, 0.0, c.base_m, c.top_m];
            } else if let Some((dst, extinction)) = slots.next() {
                let depth_m = c.top_m - c.base_m;
                *extinction = match c.kind {
                    1 => peak_extinction(c.extinction_per_m.max(updraft_extinction(depth_m))),
                    _ => peak_extinction(c.extinction_per_m),
                };
                *dst = [
                    c.coverage.clamp(0.0, 1.0),
                    c.base_m,
                    c.top_m,
                    c.kind.min(2) as f32,
                ];
                count = count.wrapping_add(1);
            }
        }
        if count == 0
            && w.cloud_cover > 0.0
            && let Some((dst, extinction)) = slots.next()
        {
            *extinction = peak_extinction(0.0);
            *dst = [
                w.cloud_cover,
                w.cloud_base_m,
                w.cloud_top_m,
                f32::from(w.cloud_type),
            ];
            count = 1;
        }
        count
    }

    fn pack_storms(&mut self, frame: &SlotAtmosphereFrame) -> u32 {
        let tc = frame.flight.hurricane;
        if tc.active {
            let [e, n] = tc.eye_en_m;
            self.cyclone = [e, n, tc.eyewall_radius_m.max(1000.0), tc.outer_radius_m];
            self.vortex = [tc.top_m, tc.intensity, tc.spin_sign, tc.base_m];
            if let Some(low) = tc.eye_cloud
                && low.coverage.is_finite()
                && low.coverage > 0.0
                && low.top_m.is_finite()
                && low.base_m.is_finite()
                && low.top_m > low.base_m
            {
                self.eye_cloud = [
                    low.coverage.min(1.0),
                    low.base_m,
                    low.top_m,
                    peak_extinction(low.extinction_per_m),
                ];
            }
            let [east, north] = tc.motion_en_m_s;
            self.cyclone_flow = [east, north, tc.holland_b, tc.peak_wind_m_s];
        }
        let wx = &frame.flight;
        let mut count = 0_u32;
        for (cell, dst) in wx
            .storms
            .iter()
            .take(wx.storm_count as usize)
            .zip(&mut self.cells)
        {
            let [e, n] = cell.center_en_m;
            let [se, sn] = cell.anvil_dir_en;
            dst.position = [e, n, cell.base_m, cell.top_m];
            dst.radii = [
                cell.core_radius_m,
                cell.anvil_radius_m,
                cell.precip_shaft_intensity,
                cell.lightning_glow,
            ];
            let [east, north] = cell.motion_en_m_s;
            dst.flow = [se, sn, east, north];
            count = count.wrapping_add(1);
        }
        count
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod probe;

#[cfg(test)]
mod tests;

/// Number of the lightning flash in progress. The shader places each flash from it.
pub(super) fn flash_number(frame: &SlotAtmosphereFrame) -> f32 {
    let cells = frame.flight.storms.iter();
    cells.map(|cell| cell.lightning_seed).fold(0.0, f32::max)
}
