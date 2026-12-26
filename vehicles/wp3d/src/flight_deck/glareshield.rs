//! Padded glareshield running from the windshield sills to a rolled aft lip, the engine fire
//! panel under its centre arch, and the master warning lamps at its outboard ends
//! (`cockpit_01`, `cockpit_04`).

use glam::{FloatExt, Vec3};

use super::shell::{inner_half_bl, post_inward};
use super::{
    COAMING_VINYL, GUARD_RED, HAZARD_YELLOW, LAMP_RED, POINTER_WHITE, SHIELD_CLOTH, interior,
};
use crate::drawing::{INCH_M, station_to_m};
use crate::faceplate::{Bank, FACEPLATE_BLACK, Face, PanelKit};
use crate::fuselage::windshield_pillar_ends;
use crate::mesh::{Inside, MeshBuilder, Wp3dMeshPrim};

/// Buttlines of the four fire handles, engine 1 to engine 4.
const FIRE_HANDLE_BL_IN: [f32; 4] = [-5.55, -1.85, 1.85, 5.55];

/// How far the handles hang below the height first taken for them, inches: `cockpit_01`, solved
/// on the engine dials, shows them this much lower.
const FIRE_DROP_IN: f32 = 1.25;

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

    let mut kit = PanelKit::default();
    let mut yellow = MeshBuilder::new();
    let mut black = MeshBuilder::new();
    let mut red = MeshBuilder::new();
    let mut lamps = MeshBuilder::new();
    let mut white = MeshBuilder::new();
    let face = Face::new(
        station_to_m(203.7, 0.0, 178.2 - FIRE_DROP_IN),
        Vec3::X,
        Vec3::Z,
    );
    // The upper corners fall with the shoulders of the hood.
    let plate = [
        [14.8, -2.0],
        [14.8, -0.3],
        [12.7, 1.2],
        [10.0, 2.3],
        [-10.0, 2.3],
        [-12.7, 1.2],
        [-14.8, -0.3],
        [-14.8, -2.0],
    ];
    kit.plate_outline(face, &plate);
    for (i, bl) in FIRE_HANDLE_BL_IN.into_iter().enumerate() {
        add_fire_handle(&mut yellow, &mut black, &mut lamps, bl);
        add_engine_numeral(&mut white, i, bl);
        for (dx, dz) in [
            (-1.15_f32, 1.1_f32),
            (1.15, 1.1),
            (-1.15, -0.4),
            (1.15, -0.4),
        ] {
            red.tube(
                face.at([bl + dx, dz]) + Vec3::NEG_Y * 0.002,
                face.at([bl + dx, dz]) + Vec3::NEG_Y * 0.006,
                0.0062,
                0.0056,
                14,
            );
        }
    }
    add_extinguisher_panels(&mut kit, &mut yellow, &mut black, &mut red, face);
    add_warning_lamps(&mut black, &mut lamps);
    add_cover_clips(&mut black);

    let mut out = vec![
        hood,
        cover,
        interior("Glareshield/FireHandlesYellow", HAZARD_YELLOW, yellow),
        interior("Glareshield/FireHandlesStripe", COAMING_VINYL, black),
        interior("Glareshield/FireGuards", GUARD_RED, red),
        interior("Glareshield/FireAndWarningRed", LAMP_RED, lamps),
        interior("Glareshield/FireHandleNumerals", POINTER_WHITE, white),
    ];
    out.extend(kit.into_prims("/Wp3d/FlightDeck/Glareshield/FirePanel", FACEPLATE_BLACK));
    out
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
                station_to_m(fs + aft, bl, wl - drop)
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
            station_to_m(fs + 0.1, bl, wl - 0.22),
            Vec3::X * 0.011,
            Vec3::Z * 0.0085,
            Vec3::Y * 0.0065,
            0.003,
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

/// Tapered T-shaped pull handle in diagonal yellow and black, over its dark slot.
fn add_fire_handle(
    yellow: &mut MeshBuilder,
    black: &mut MeshBuilder,
    lamps: &mut MeshBuilder,
    bl: f32,
) {
    let fs = 204.35_f32;
    let half_width = |wl: f32| 0.34 + 0.30 * ((wl - 176.9) / 3.2).clamp(0.0, 1.0);
    let front = |bl_off: f32, wl: f32| station_to_m(fs, bl + bl_off, wl - FIRE_DROP_IN);
    let outline = [
        front(-half_width(176.9), 176.9),
        front(half_width(176.9), 176.9),
        front(half_width(180.1), 180.1),
        front(-half_width(180.1), 180.1),
    ];
    yellow.polygon(&outline, Vec3::NEG_Y);
    let depth = Vec3::Y * (0.5 * INCH_M);
    for (a, b) in outline.iter().zip(outline.iter().cycle().skip(1)) {
        let outward = (*a + *b) * 0.5 - station_to_m(fs, bl, 178.5 - FIRE_DROP_IN);
        yellow.polygon(&[*a, *b, *b + depth, *a + depth], outward);
    }
    for band in 0..3_u32 {
        let wl = 177.35 + 0.80 * band as f32;
        let w = half_width(wl);
        let lift = Vec3::NEG_Y * 0.0004;
        black.polygon(
            &[
                front(-w, wl) + lift,
                front(w, wl + 0.42) + lift,
                front(w, wl + 0.78) + lift,
                front(-w, wl + 0.36) + lift,
            ],
            Vec3::NEG_Y,
        );
    }
    lamps.cuboid(
        station_to_m(203.95, bl - 0.36, 176.35 - FIRE_DROP_IN),
        station_to_m(203.70, bl + 0.36, 176.80 - FIRE_DROP_IN),
    );
}

/// Strokes of the numerals 1 to 4 on a unit cell, as `(x0, y0, x1, y1)`.
fn numeral_strokes(index: usize) -> &'static [[f32; 4]] {
    match index {
        0 => &[[0.5, 0.0, 0.5, 1.0]],
        1 => &[
            [0.0, 1.0, 1.0, 1.0],
            [1.0, 1.0, 1.0, 0.5],
            [1.0, 0.5, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
        ],
        2 => &[
            [0.0, 1.0, 1.0, 1.0],
            [1.0, 1.0, 1.0, 0.0],
            [0.2, 0.5, 1.0, 0.5],
            [1.0, 0.0, 0.0, 0.0],
        ],
        _ => &[
            [0.0, 1.0, 0.0, 0.4],
            [0.0, 0.4, 1.0, 0.4],
            [0.8, 1.0, 0.8, 0.0],
        ],
    }
}

fn add_engine_numeral(white: &mut MeshBuilder, index: usize, bl: f32) {
    let at = |x: f32, y: f32| {
        station_to_m(
            204.40,
            bl - 0.13 + 0.26 * x,
            179.55 - FIRE_DROP_IN + 0.40 * y,
        )
    };
    for &[x0, y0, x1, y1] in numeral_strokes(index) {
        let (a, b) = (at(x0, y0), at(x1, y1));
        let along = (b - a) * 0.5;
        let side = along.cross(Vec3::Y).normalize_or(Vec3::X);
        white.slab((a + b) * 0.5, along, side * 0.0009, Vec3::Y * 0.0004);
    }
}

/// Hatched extinguisher transfer plates with their selector, flanked by red guarded switches.
fn add_extinguisher_panels(
    kit: &mut PanelKit,
    yellow: &mut MeshBuilder,
    black: &mut MeshBuilder,
    red: &mut MeshBuilder,
    face: Face,
) {
    let n = face.normal();
    for side in [-1.0_f32, 1.0] {
        let c = face.at([side * 10.4, 0.35]) + n * 0.0032;
        yellow.slab(c, Vec3::X * 0.036, Vec3::Z * 0.026, n * 0.0008);
        for stripe in -2..=2_i32 {
            let mid = c + n * 0.0011 + Vec3::X * (0.0145 * stripe as f32);
            black.slab(
                mid,
                Vec3::new(0.0055, 0.0, 0.0255),
                Vec3::X * 0.0032,
                n * 0.0002,
            );
        }
        black.fluted(c + n * 0.0008, n, 0.0115, 0.014, 8);
        red.casting(
            face.at([side * 8.0, 0.0]) + n * 0.008,
            Vec3::X * 0.0085,
            Vec3::Z * 0.0185,
            n * 0.007,
            0.003,
        );
        for (x, y) in [
            (12.5_f32, 0.2_f32),
            (13.5, -0.4),
            (12.5, -1.2),
            (13.5, -1.4),
        ] {
            kit.toggle(face, [side * x, y]);
        }
        kit.legend(face, [side * 10.4, -1.25], 2.6);
        kit.legend(face, [side * 10.4, -1.60], 1.9);
    }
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
