//! Which gates of a ray may hold echo of the ground.

use sim_rf::{BentEarth, RfError, RfScene};

use super::TailSpec;
use super::pencil::Aim;

/// Rain this close above the beam's lower edge, metres over the ground, may
/// be drowned by the ground's echo.
const GROUND_MARGIN_M: f64 = 300.0;
/// Echo that comes up through the side lobes starts at the aircraft's height
/// above the ground and is loud over this much more range, metres.
const RING_M: f64 = 2_000.0;
/// Range by which it may start early, metres: rough ground, and the length of
/// the pulse.
const RING_LEAD_M: f64 = 300.0;

/// Heights along one ray over the ground under the aircraft. The radio
/// altimeter's reading there stands for the ground all along the ray.
pub(super) struct Clearance {
    pub(super) earth: BentEarth,
    pub(super) elevation_rad: f64,
    ground_m: f64,
    above_m: f64,
    beam_rad: f64,
}

impl Clearance {
    pub(super) fn of_ray(spec: &TailSpec, aim: &Aim, scene: RfScene<'_>) -> Result<Self, RfError> {
        let ground_m = scene
            .ground_at(0.0, &aim.antenna)?
            .map_or(0.0, |patch| patch.height_m);
        Ok(Self {
            earth: BentEarth::from_height(aim.antenna.height_m),
            elevation_rad: libm::asin((-aim.axis.z).clamp(-1.0, 1.0)),
            ground_m,
            above_m: aim.antenna.height_m - ground_m,
            beam_rad: spec.set.vertical_beamwidth_deg.to_radians(),
        })
    }

    pub(super) fn height_m(&self, range_m: f64) -> f64 {
        self.earth.height_m(range_m, self.elevation_rad)
    }

    /// Whether the main beam passes well over the ground at `range_m`.
    pub(super) fn over_ground(&self, range_m: f64) -> bool {
        self.height_m(range_m) - self.ground_m > range_m * self.beam_rad + GROUND_MARGIN_M
    }

    /// Whether `range_m` lies in the ring of ground echo that the side lobes
    /// pick up straight below and just beyond.
    pub(super) fn in_ring(&self, range_m: f64) -> bool {
        (-RING_LEAD_M..RING_M).contains(&(range_m - self.above_m))
    }
}
