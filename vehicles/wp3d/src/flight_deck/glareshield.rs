//! Padded glareshield running from the windshield sills to a rolled aft lip, and the master
//! warning lamps at its outboard ends
//! (`cockpit_01`, `cockpit_04`).

use glam::{FloatExt, Vec3};

use super::shell::{inner_half_bl, post_inward};
use super::{COAMING_VINYL, LAMP_RED, SHIELD_CLOTH, interior};
use crate::drawing::{INCH_M, station_to_m};
use crate::faceplate::{Bank, FACEPLATE_BLACK, Face, PanelKit};
use crate::fuselage::windshield_pillar_ends;
use crate::mesh::{Inside, MeshBuilder, Wp3dMeshPrim};

/// Half-width of the hood along its aft lip, inches.
const HOOD_HALF_BL_IN: f32 = 44.0;

fn ramp(x: f32, from: f32, to: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Aft lip of the glareshield at buttline `bl`: station and waterline, inches. Its lower edge was
/// cast from thirteen points of `cockpit_01` onto `FS 205`, good to about half an inch: level
/// over the fire handles, a steep shoulder on each side, then nearly level to the side windows.
pub(super) fn lip(bl: f32) -> (f32, f32) {
    let a = bl.abs();
    let wl = 180.6
        - 0.5 * (a / 11.0).min(1.0).powi(2)
        - 3.1 * ramp(a, 10.0, 18.0)
        - 2.2 * ramp(a, 33.0, 46.0);
    let fs = 204.8 + 0.9 * ramp(a, 12.0, 21.0) + 5.6 * ramp(a, 24.0, 46.0);
    (fs, wl)
}

/// Point tucked under the windshield sill trim, `across` of the way from the centreline to the
/// posts beside the side windows.
fn sill(across: f32) -> Vec3 {
    let [_, a, b, c, d, _] = windshield_pillar_ends().map(|(sill, _)| sill);
    let line @ [first, .., last] =
        [a, b, c, d].map(|p| p + post_inward(p) * 0.045 - Vec3::Z * 0.008);
    let x = first.x.lerp(last.x, 0.5 * (across + 1.0));
    line.windows(2)
        .find_map(|pair| {
            let &[p, q] = pair else { return None };
            (x <= q.x).then(|| p.lerp(q, ((x - p.x) / (q.x - p.x)).clamp(0.0, 1.0)))
        })
        .unwrap_or(last)
}

/// Builds the glareshield, fire panel, and warning lamp prims.
pub(super) fn prims() -> Vec<Wp3dMeshPrim> {
    let mut vinyl = MeshBuilder::new();
    let mut cloth = MeshBuilder::new();
    build_hood(&mut cloth, &mut vinyl);
    build_backing(&mut vinyl);
    let mut hood = interior("Glareshield/Coaming", COAMING_VINYL, vinyl);
    hood.double_sided = true;
    let mut cover = interior("Glareshield/GlareshieldCover", SHIELD_CLOTH, cloth);
    cover.double_sided = true;

    let mut black = MeshBuilder::new();
    let mut lamps = MeshBuilder::new();
    add_warning_lamps(&mut black, &mut lamps);
    add_cover_clips(&mut black);
    vec![
        hood,
        cover,
        interior("Glareshield/Fittings", COAMING_VINYL, black),
        interior("Glareshield/MasterWarningRed", LAMP_RED, lamps),
    ]
}

/// How much further than its even width the cover hangs over the edge at buttline `bl`: old
/// cloth pulled down unevenly between the clips. Set by eye after `cockpit_01`.
fn slack(bl: f32) -> f32 {
    0.30 * (bl * 0.62 + 0.4).sin() + 0.22 * (bl * 1.37 + 2.0).sin()
}

/// The pale cover over the top, drawn down round the aft edge and clipped there, and the dark
/// underside (`cockpit_01`).
fn build_hood(cloth: &mut MeshBuilder, vinyl: &mut MeshBuilder) {
    let bls: Vec<f32> = (-44..=44_i32)
        .map(|i| i as f32 / 44.0 * HOOD_HALF_BL_IN)
        .collect();
    let across = |blend: f32, rise: f32| -> Vec<Vec3> {
        bls.iter()
            .map(|&bl| {
                let (fs, wl) = lip(bl);
                // Hand-laid padding: a slow ripple along the span keeps the top from reading as sheet metal.
                let ripple = 0.10 * (bl * 0.41).sin() + 0.06 * (bl * 0.93 + 1.0).sin();
                sill(bl / HOOD_HALF_BL_IN).lerp(station_to_m(fs, bl, wl), blend)
                    + Vec3::Z * (rise * (1.0 + ripple) * INCH_M)
            })
            .collect()
    };
    let below = |aft: f32, drop: f32| -> Vec<Vec3> {
        bls.iter()
            .map(|&bl| {
                let (fs, wl) = lip(bl);
                station_to_m(fs + aft, bl, wl - drop - drop.min(0.52) * slack(bl))
            })
            .collect()
    };
    cloth.loft_open(
        &[
            across(0.0, 0.0),
            across(0.12, 0.35),
            across(0.35, 0.60),
            across(0.65, 0.62),
            across(0.90, 0.42),
            across(0.95, 0.40),
            below(0.05, 0.02),
            below(0.24, 0.20),
            below(0.20, 0.52),
        ],
        Inside::ReverseWinding,
    );
    vinyl.loft_open(
        &[below(0.20, 0.52), below(0.0, 0.62), below(-3.6, 1.05)],
        Inside::ReverseWinding,
    );
}

/// Spring clips that hold the cover along the aft edge.
fn add_cover_clips(black: &mut MeshBuilder) {
    for bl in [
        -39.5_f32, -31.0, -24.5, -14.0, -7.5, 7.5, 14.0, 24.5, 31.0, 39.5,
    ] {
        let (fs, wl) = lip(bl);
        black.casting(
            station_to_m(fs + 0.22, bl, wl - 0.30 - 0.6 * slack(bl)),
            Vec3::X * 0.012,
            Vec3::Z * 0.0062,
            Vec3::Y * 0.0030,
            0.002,
        );
    }
}

/// Dark closure from the underside of the hood down behind the instrument board. It runs out to
/// the lining on both sides, so that no daylight shows over the board (`cockpit_01`, `cockpit_04`).
fn build_backing(vinyl: &mut MeshBuilder) {
    let row = |aft: f32, drop: f32, lowest: f32| -> Vec<Vec3> {
        (-26..=26_i32)
            .map(|i| {
                let bl = 2.0 * i as f32;
                let (lip_fs, lip_wl) = lip(bl);
                let fs = 201.0 + (lip_fs - 3.6 - 201.0) * aft;
                let wl = (lip_wl - 1.05 - drop).max(lowest);
                let half = inner_half_bl(fs, wl) - 0.4;
                station_to_m(fs, bl.clamp(-half, half), wl)
            })
            .collect()
    };
    vinyl.loft_open(
        &[
            row(1.0, 0.0, 0.0),
            row(0.0, 1.0, 0.0),
            row(0.0, 6.0, 160.0),
            row(0.0, 40.0, 156.0),
        ],
        Inside::ReverseWinding,
    );
}

fn add_warning_lamps(black: &mut MeshBuilder, lamps: &mut MeshBuilder) {
    for side in [-1.0_f32, 1.0] {
        let bl = side * 37.5;
        let (fs, wl) = lip(bl);
        let c = station_to_m(fs + 1.1, bl, wl - 1.4);
        black.casting(c, Vec3::X * 0.030, Vec3::Z * 0.019, Vec3::Y * 0.014, 0.005);
        lamps.slab(
            c + Vec3::NEG_Y * 0.0145,
            Vec3::X * 0.020,
            Vec3::Z * 0.0085,
            Vec3::Y * 0.001,
        );
    }
}

/// Switch panels standing on the instrument board below the glareshield ends.
pub(super) fn outboard_subpanels() -> Vec<Wp3dMeshPrim> {
    let mut kit = PanelKit::default();
    for side in [-1.0_f32, 1.0] {
        let face = Face::new(station_to_m(207.0, side * 38.1, 165.0), Vec3::X, Vec3::Z);
        kit.bank(face, [0.0, 1.0], [3.4, 5.6], Bank::Switches);
        kit.bank(face, [0.0, -3.4], [3.4, 3.0], Bank::Selectors);
    }
    kit.into_prims("/Wp3d/FlightDeck/InstrumentPanel/Outboard", FACEPLATE_BLACK)
}
