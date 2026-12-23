//! A slice of the air across the flight path.

use core::f32::consts::TAU;
use std::sync::Arc;

use super::TailView;
use crate::tail::{TailBeam, TailGate, TailRadar, TailRay};

/// Directions a slice tells apart, all round.
const DIRECTIONS: usize = 720;
/// Directions a ray may stand in for on either side of its own: rays lie a
/// degree apart, and a rolling aircraft spreads them.
const FILL: usize = 3;
/// Twice the radius of the 4/3 Earth that a beam seems to bend over, km.
const BENT_EARTH_KM: f32 = 2.0 * 8_495.0;

/// One ray, seen along the flight path.
#[derive(Debug, Clone)]
struct Spoke {
    ray: Arc<TailRay>,
    /// Gates it runs through for each km across the slice.
    gates_per_km: f32,
}

/// The fore beam's newest sweep, laid out by direction across the flight path
/// rather than about the fuselage, so that the picture stays level as the
/// aircraft banks.
#[derive(Debug, Clone, Default)]
pub(super) struct Section {
    spokes: Vec<Spoke>,
    /// Spoke in each direction clockwise from straight up.
    directions: Vec<Option<u16>>,
    swept: Option<u16>,
    range_km: f32,
    height_km: f32,
}

impl Section {
    pub(super) fn gather(&mut self, radar: &TailRadar, view: &TailView, range_km: f64) {
        self.range_km = range_km as f32;
        self.height_km = (view.position.height_m * 1.0e-3) as f32;
        self.spokes.clear();
        self.directions.clear();
        self.directions.resize(DIRECTIONS, None);
        self.swept = None;
        let (sin, cos) = view.heading_deg.to_radians().sin_cos();
        let newest = radar.newest_ray().map(|ray| ray.at);
        for ray in radar.beam_rays(TailBeam::Fore) {
            let d = ray.direction_ned;
            let (right, up) = ((d.y * cos - d.x * sin) as f32, (-d.z) as f32);
            let share = right.hypot(up);
            // A ray along the flight path crosses the slice nowhere.
            if share.is_nan() || share < 0.1 {
                continue;
            }
            let number = self.spokes.len() as u16;
            let place = direction(right, up);
            for off in 0..=FILL {
                for at in [place + off, place + DIRECTIONS - off] {
                    let slot = self.directions.get_mut(at % DIRECTIONS);
                    if let Some(slot) = slot.filter(|slot| off == 0 || slot.is_none()) {
                        *slot = Some(number);
                    }
                }
            }
            if newest == Some(ray.at) {
                self.swept = Some(number);
            }
            self.spokes.push(Spoke {
                gates_per_km: 1.0e3 / (share * ray.gate_m as f32),
                ray: Arc::clone(ray),
            });
        }
    }

    /// The reading `across` the slice as a share of its range and `height_km`
    /// over the sea, and whether the antenna points there now.
    pub(super) fn at(&self, across: f32, height_km: f32) -> (Option<&TailGate>, bool) {
        let right = across * self.range_km;
        let up = height_km - self.height_km - right * right / BENT_EARTH_KM;
        let number = self.directions.get(direction(right, up) % DIRECTIONS);
        let Some(number) = number.copied().flatten() else {
            return (None, false);
        };
        let gate = self.spokes.get(usize::from(number)).and_then(|spoke| {
            let gate = right.hypot(up) * spoke.gates_per_km;
            spoke.ray.gates.get(gate as usize)
        });
        (gate, self.swept == Some(number))
    }
}

/// Number of the direction clockwise from straight up, looking forward.
fn direction(right: f32, up: f32) -> usize {
    let turn = (right.atan2(up) / TAU).rem_euclid(1.0);
    (turn * DIRECTIONS as f32) as usize % DIRECTIONS
}
