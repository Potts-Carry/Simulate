//! Airframe anchors measured from WP-3D mesh prims (with exact NASA
//! `548-HDBK-0001` / Lockheed station equations in [`crate::drawing`] and
//! [`crate::stations`]) so markings, cheatlines, panel seams, and T56 exhaust
//! soot align seamlessly with the built geometry without hardware-vertex noise.

use glam::Vec3;

use super::Wp3dSkinError;
use crate::drawing::{
    DATUM_FS_IN, DATUM_WL_IN, INCH_M, NOSE_APEX_FS_IN, bl_to_x, fs_to_y, station_to_m, wl_to_z,
};
use crate::mesh::Wp3dMeshPrim;
use crate::stations::{NACELLE_SPECS, htail_station, vtail_station, wing_station};

/// Metres per inch (exact match to [`INCH_M`]).
pub(crate) const M_PER_IN: f32 = INCH_M;

/// Measured / station-calibrated WP-3D airframe anchors in aircraft metres
/// (`+X` right, `+Y` forward, `+Z` up).
#[derive(Clone, Debug)]
pub(crate) struct Anchors {
    /// Longitudinal `Y` corresponding to Lockheed `FS 0`, metres.
    fs0_y: f32,
    /// Vertical `Z` corresponding to Lockheed `WL 0`, metres.
    wl0_z: f32,
    /// Overwing Allison `T56-A-14` exhaust exit centres (#1..#4), aircraft metres.
    pub(crate) exhausts: [Vec3; 4],
    /// Nacelle thrust-line centres (#1..#4), aircraft metres.
    pub(crate) nacelles: [Vec3; 4],
}

impl Anchors {
    /// Measures anchors from `prims`, using exact analytical NASA `548-HDBK-0001`
    /// wing/tail equations (immune to flap cutouts and hardware vertices).
    ///
    /// # Errors
    /// Returns [`Wp3dSkinError::MissingAnchor`] when `prims` is non-empty yet
    /// contains no recognizable `/Wp3d/` exterior skin prims at all.
    pub(crate) fn measure(prims: &[Wp3dMeshPrim]) -> Result<Self, Wp3dSkinError> {
        let mut anchors = Self::analytical();
        if prims.is_empty() {
            return Ok(anchors);
        }
        let has_exterior = prims.iter().any(|p| is_exterior_anchor_prim(&p.prim_path));
        if !has_exterior {
            return Err(Wp3dSkinError::MissingAnchor {
                prim: "/Wp3d/Fuselage/Shell",
            });
        }
        if let Some(nose_y) = measure_fuselage_nose_y(prims) {
            let expected = fs_to_y(NOSE_APEX_FS_IN);
            if (nose_y - expected).abs() < 0.75 {
                anchors.fs0_y = nose_y + NOSE_APEX_FS_IN * M_PER_IN;
            }
        }
        Ok(anchors)
    }

    fn analytical() -> Self {
        let exhausts =
            NACELLE_SPECS.map(|n| station_to_m(n.exhaust_exit_fs_in, n.bl_in, n.exhaust_wl_in));
        let nacelles =
            NACELLE_SPECS.map(|n| station_to_m(n.prop_disk_fs_in, n.bl_in, n.thrust_wl_in));
        Self {
            fs0_y: DATUM_FS_IN * M_PER_IN,
            wl0_z: -DATUM_WL_IN * M_PER_IN,
            exhausts,
            nacelles,
        }
    }

    /// Converts aircraft `Y` (metres) to Lockheed Fuselage Station (`FS`, inches).
    pub(crate) fn fs_in(&self, y_m: f32) -> f32 {
        (self.fs0_y - y_m) / M_PER_IN
    }

    /// Converts aircraft `X` (metres) to Lockheed Butt Line (`BL`, inches, `+` starboard).
    pub(crate) fn bl_in(&self, x_m: f32) -> f32 {
        x_m / M_PER_IN
    }

    /// Converts aircraft `Z` (metres) to Lockheed Water Line (`WL`, inches).
    pub(crate) fn wl_in(&self, z_m: f32) -> f32 {
        (z_m - self.wl0_z) / M_PER_IN
    }

    /// Converts `(FS, BL, WL)` inches to aircraft metres using this anchor frame.
    pub(crate) fn station_m(&self, fs_in: f32, bl_in: f32, wl_in: f32) -> Vec3 {
        Vec3::new(
            bl_to_x(bl_in),
            self.fs0_y - fs_in * M_PER_IN,
            self.wl0_z + wl_in * M_PER_IN,
        )
    }

    /// Exact analytical wing leading and trailing edge `Y` (metres) at span `x_m`.
    pub(crate) fn wing_chord(&self, x_m: f32) -> (f32, f32) {
        let (le_y, te_y, ..) = wing_station(x_m);
        (le_y, te_y)
    }

    /// Horizontal tail leading and trailing edge `Y` (metres) at span `x_m`.
    pub(crate) fn htail_chord(&self, x_m: f32) -> (f32, f32) {
        let (le_y, te_y, ..) = htail_station(x_m);
        (le_y, te_y)
    }

    /// Vertical tail leading and trailing edge `Y` (metres) at height `z_m`.
    pub(crate) fn vtail_chord(&self, z_m: f32) -> (f32, f32) {
        let (le_y, te_y, _) = vtail_station(z_m);
        (le_y, te_y)
    }

    /// Wing chord fraction `0..1` (0 = LE, 1 = TE) at `(x_m, y_m)`.
    pub(crate) fn wing_chord_frac(&self, x_m: f32, y_m: f32) -> f32 {
        let (le_y, te_y) = self.wing_chord(x_m);
        let chord = (le_y - te_y).max(1e-3);
        (le_y - y_m) / chord
    }

    /// Horizontal tail chord fraction `0..1` at `(x_m, y_m)`.
    pub(crate) fn htail_chord_frac(&self, x_m: f32, y_m: f32) -> f32 {
        let (le_y, te_y) = self.htail_chord(x_m);
        let chord = (le_y - te_y).max(1e-3);
        (le_y - y_m) / chord
    }

    /// Analytical fuselage waterline `z` offset (metres) for a given `wl_in`.
    pub(crate) fn wl_m(&self, wl_in: f32) -> f32 {
        wl_to_z(wl_in) + (self.wl0_z + DATUM_WL_IN * M_PER_IN)
    }
}

fn is_exterior_anchor_prim(path: &str) -> bool {
    let Some(rel) = path.strip_prefix("/Wp3d/") else {
        return false;
    };
    rel.starts_with("Fuselage/")
        || rel.starts_with("Wing/")
        || rel.starts_with("Empennage/")
        || rel.starts_with("Tail/")
        || rel.starts_with("Nacelles/")
        || rel.starts_with("Powerplant/")
}

fn measure_fuselage_nose_y(prims: &[Wp3dMeshPrim]) -> Option<f32> {
    let mut best = f32::NEG_INFINITY;
    for p in prims.iter().filter(|p| {
        (p.prim_path.starts_with("/Wp3d/Fuselage/") || p.prim_path == "/Wp3d/Radome/NoseCband")
            && !p.prim_path.contains("Probe")
            && !p.prim_path.contains("Gust")
    }) {
        let m = p.rest_to_aircraft.as_mat4();
        for v in &p.vertices {
            let pt = m.transform_point3(Vec3::from(v.position));
            if pt.x.abs() < 0.35 {
                best = best.max(pt.y);
            }
        }
    }
    best.is_finite().then_some(best)
}
