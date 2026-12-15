//! Per-eye world anchoring and packing for volumetric clouds and projected shadows.

use bytemuck::{Pod, Zeroable};
use glam::{DVec3, Vec2};

mod sampling;

use super::{AtmosphereQuality, SlotAtmosphereFrame};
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
}

#[derive(Clone, Copy, Default)]
pub(super) struct History {
    eye: DVec3,
    sun: DVec3,
    quality: AtmosphereQuality,
    elapsed_s: f32,
    history_frames: u32,
    decks: [[f32; 4]; 4],
    // Positions are body-fixed. Movement of the observer must not be
    // mistaken for a new storm when comparing two eye-relative frames.
    centers: [DVec3; 3],
    vortex: [f32; 4],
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
            && self
                .centers
                .iter()
                .zip(prev.centers)
                .all(|(a, b)| a.distance_squared(b) < 250.0 * 250.0)
            && self.wind.distance(prev.wind) < 3.0
            && self.cirrus_range == prev.cirrus_range
            && (self.cirrus - prev.cirrus).abs() < 0.08
            && self.decks.iter().zip(prev.decks).all(|(a, b)| {
                let [ca, ba, ta, ka] = *a;
                let [cb, bb, tb, kb] = b;
                ka == kb
                    && (ca - cb).abs() < 0.08
                    && (ba - bb).abs() < 80.0
                    && (ta - tb).abs() < 100.0
            })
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
            decks: data.decks,
            cyclone_radius_m: if tc.active { tc.eyewall_radius_m } else { 0.0 },
            centers: [center(data.cyclone), a, b],
            vortex: data.vortex,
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

    fn pack_layers(&mut self, frame: &SlotAtmosphereFrame) -> u32 {
        let w = frame.weather.sanitized();
        self.state = [0.0, 0.0, 8_800.0, 10_600.0];
        let mut count = 0_u32;
        let mut slots = self.decks.iter_mut();
        for c in frame
            .flight
            .clouds
            .iter()
            .take(frame.flight.cloud_count as usize)
        {
            if c.coverage <= 0.0 || c.top_m <= c.base_m {
                continue;
            }
            if c.kind == 3 {
                self.state = [0.0, 0.0, c.base_m, c.top_m];
            } else if let Some(dst) = slots.next() {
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
            && let Some(dst) = slots.next()
        {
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
mod tests {
    use super::*;

    #[test]
    fn brief_window_interruption_requires_a_full_cloud_and_reflection_refresh()
    -> Result<(), crate::MapAdapterError> {
        let stamp = crate::conformal_stamp_from_pose(
            sim_core::SimInstant::START,
            &sim_core::CameraPoseEcef {
                position_ecef: DVec3::X * 6_380_000.0,
                orientation: glam::DQuat::IDENTITY,
            },
            crate::symmetric_frustum(1.0, 1280, 720, 0.1, 100_000.0)?,
            0.0,
        )?;
        let mut frame = SlotAtmosphereFrame {
            stamp,
            size_px: [1280, 720],
            sun_enu: DVec3::Z,
            moon_enu: None,
            daylight: 1.0,
            sun_visible_fraction: 1.0,
            elapsed_s: 0.0,
            weather: crate::AtmosphereWeatherParams {
                cloud_cover: 0.5,
                ..Default::default()
            },
            flight: Default::default(),
            atmosphere_enabled: true,
            prev_clip_from_curr_enu: crate::clip_from_anchor_enu(&stamp),
            reset_history: true,
        };
        let mut history = None;
        for (reset, age) in [(true, 0), (false, 1), (false, 2), (true, 0), (false, 1)] {
            frame.elapsed_s += 0.016;
            frame.reset_history = reset;
            let (clouds, can_reflect) = CloudFieldGpu::prepare(&frame, &mut history, [853, 480]);
            assert_eq!(can_reflect, age != 0);
            assert_eq!(clouds.sampling, [853, 480, age, u32::from(age != 0)]);
        }
        // Repeating the jitter sequence must not reset temporal blending.
        if let Some(last) = &mut history {
            last.history_frames = 4095;
        }
        let (clouds, can_reflect) = CloudFieldGpu::prepare(&frame, &mut history, [853, 480]);
        let [_, _, _, phase] = clouds.origin;
        assert_eq!(phase, 0.0);
        assert_eq!(clouds.sampling, [853, 480, 4096, 1]);
        assert!(can_reflect);
        Ok(())
    }

    #[test]
    fn changing_quality_restarts_accumulation_even_when_cloud_dimensions_match() {
        let size = [1920, 1080];
        let high = History {
            sun: DVec3::Z,
            quality: AtmosphereQuality::High,
            ..History::default()
        };
        let compact = History {
            quality: AtmosphereQuality::Compact,
            ..high
        };
        assert_eq!(
            cloud_resolution(size, high.quality),
            cloud_resolution(size, compact.quality)
        );
        assert!(high.compatible(&high));
        assert!(!compact.compatible(&high));
        assert!(!high.compatible(&compact));
    }

    #[test]
    fn reject_teleports_wind_reversals_and_changed_cloud_layers() {
        let original = History {
            eye: DVec3::X * 6_373_500.0,
            sun: DVec3::Z,
            centers: [DVec3::X * 6_371_000.0, DVec3::ZERO, DVec3::ZERO],
            wind: Vec2::Y * 7.0,
            ..History::default()
        };
        let mut next = History {
            elapsed_s: 0.1,
            eye: original.eye + DVec3::Z * 32.0,
            ..original
        };
        assert!(next.compatible(&original));
        next.elapsed_s = -1.0;
        assert!(!next.compatible(&original));
        next.elapsed_s = 0.2;
        next.centers = [DVec3::Y * 6_371_000.0, DVec3::ZERO, DVec3::ZERO];
        assert!(!next.compatible(&original));
        next.centers = original.centers;
        next.wind = -original.wind;
        assert!(!next.compatible(&original));
        next.wind = original.wind;
        next.cirrus = 0.8;
        assert!(!next.compatible(&original));
    }
}
