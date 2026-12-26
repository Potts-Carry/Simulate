//! Flight-deck side consoles (nosewheel steering wheel, oxygen regulators, communication
//! boxes, and map lights) and the padded band over the windshield.

use glam::Vec3;

use super::shell::post_inward;
use super::{CADMIUM, COAMING_VINYL, CONSOLE_SLATE, DECK_GREY, LAMP_WARM, interior, overhead};
use crate::cabin_contract::FLIGHT_DECK_FLOOR_WL_IN;
use crate::drawing::station_to_m;
use crate::faceplate::{Bank, FACEPLATE_BLACK, Face, PanelKit};
use crate::fuselage::windshield_pillar_ends;
use crate::mesh::{Inside, MeshBuilder, Wp3dMeshPrim};

/// Inboard face of the side consoles, inches from the centreline.
const CONSOLE_FACE_BL_IN: f32 = 42.6;
/// Top of the side consoles, inches.
const CONSOLE_TOP_WL_IN: f32 = 155.0;

/// Builds the side consoles and the band over the windshield.
pub(super) fn prims() -> Vec<Wp3dMeshPrim> {
    let mut out = side_consoles();
    out.push(header_band());
    out
}

fn side_consoles() -> Vec<Wp3dMeshPrim> {
    let mut body = MeshBuilder::new();
    let mut metal = MeshBuilder::new();
    let mut dark = MeshBuilder::new();
    let mut warm = MeshBuilder::new();
    let mut kit = PanelKit::default();
    let mut covers = PanelKit::default();
    for side in [-1.0_f32, 1.0] {
        let (a, b) = (side * CONSOLE_FACE_BL_IN, side * 51.0);
        body.cuboid(
            station_to_m(258.0, a.min(b), FLIGHT_DECK_FLOOR_WL_IN),
            station_to_m(214.0, a.max(b), CONSOLE_TOP_WL_IN),
        );
        let top = Face::new(
            station_to_m(236.0, side * 46.8, CONSOLE_TOP_WL_IN),
            Vec3::X,
            Vec3::Y,
        );
        kit.bank(top, [0.0, 15.0], [7.8, 9.0], Bank::Selectors);
        kit.bank(top, [0.0, 5.6], [7.8, 9.0], Bank::Switches);
        kit.bank(top, [0.0, -4.0], [7.8, 9.4], Bank::Keys);
        kit.bank(top, [0.0, -14.4], [7.8, 10.2], Bank::Selectors);
        let inboard = Face::new(
            station_to_m(236.0, side * CONSOLE_FACE_BL_IN, 144.0),
            Vec3::NEG_Y * side,
            Vec3::Z,
        );
        // No photograph shows the inboard sides: plain access covers, screwed on.
        for (x, w) in [(-13.0_f32, 13.0_f32), (0.0, 12.0), (13.0, 13.0)] {
            covers.plate(inboard, [x * side, 0.0], [w, 9.0]);
        }
        add_map_lamp(side, &mut metal, &mut dark, &mut warm);
    }
    build_nosewheel_tiller(&mut dark, &mut metal);
    let mut out = vec![
        interior("SideConsoles/Body", CONSOLE_SLATE, body),
        interior("SideConsoles/Hardware", CADMIUM, metal),
        interior("SideConsoles/TillerAndLamps", COAMING_VINYL, dark),
        interior("SideConsoles/MapLamps", LAMP_WARM, warm),
    ];
    out.extend(kit.into_prims("/Wp3d/FlightDeck/SideConsoles/", FACEPLATE_BLACK));
    out.extend(covers.into_prims("/Wp3d/FlightDeck/SideConsoles/Access", DECK_GREY));
    out
}

/// Gooseneck map light on the sidewall.
fn add_map_lamp(
    side: f32,
    metal: &mut MeshBuilder,
    dark: &mut MeshBuilder,
    warm: &mut MeshBuilder,
) {
    let inward = -side;
    let neck = [
        station_to_m(219.0, side * 50.0, 160.0),
        station_to_m(219.6, side * 48.6, 163.4),
        station_to_m(220.6, side * 46.0, 165.4),
        station_to_m(221.4, side * 43.4, 165.2),
    ];
    metal.conduit(&neck, 0.0045, 10);
    let head = station_to_m(221.4, side * 43.4, 165.2);
    let aim = Vec3::new(inward * 0.5, -0.2, -0.8).normalize_or(Vec3::NEG_Z);
    dark.tube(head - aim * 0.012, head + aim * 0.026, 0.012, 0.017, 16);
    warm.ellipsoid(head + aim * 0.025, Vec3::splat(0.011), 10, 6);
}

fn build_nosewheel_tiller(dark: &mut MeshBuilder, metal: &mut MeshBuilder) {
    let hub = station_to_m(221.0, -45.5, 157.0);
    let shaft_dir = Vec3::new(0.62, -0.42, 0.66).normalize_or(Vec3::X);
    let wheel_c = hub + shaft_dir * 0.085;
    metal.tube(hub - shaft_dir * 0.04, wheel_c, 0.016, 0.014, 16);
    metal.tube(wheel_c, wheel_c + shaft_dir * 0.018, 0.028, 0.024, 18);
    let u = shaft_dir.any_orthonormal_vector();
    let v = shaft_dir.cross(u);
    let rim_r = 0.090_f32;
    let around = |t: f32| {
        let (s, c) = (std::f32::consts::TAU * t).sin_cos();
        wheel_c + (u * c + v * s) * rim_r
    };
    let rim: Vec<Vec3> = (0..=36_u32).map(|i| around(i as f32 / 36.0)).collect();
    dark.conduit(&rim, 0.010, 12);
    for spoke in 0..3_u32 {
        metal.tube(wheel_c, around(spoke as f32 / 3.0), 0.006, 0.005, 8);
    }
}

/// Padded band from the windshield header back to the front edge of the overhead panels, which
/// closes the space between them (`cockpit_01`, `cockpit_02`).
fn header_band() -> Wp3dMeshPrim {
    const STEPS: u32 = 48;
    /// Depth of the header trim inside the skin, metres.
    const TRIM_M: f32 = 0.066;
    let [_, a, b, c, d, _] = windshield_pillar_ends().map(|(_, header)| header);
    let line @ [.., last] = [a, b, c, d].map(|p| p + post_inward(p) * TRIM_M);
    let header = |x: f32| -> Vec3 {
        line.windows(2)
            .find_map(|pair| {
                let &[p, q] = pair else { return None };
                (x <= q.x).then(|| p.lerp(q, ((x - p.x) / (q.x - p.x)).clamp(0.0, 1.0)))
            })
            .unwrap_or(last)
    };
    let half = last.x;
    let (front, back): (Vec<Vec3>, Vec<Vec3>) = (0..=STEPS)
        .map(|i| {
            let x = half * (2.0 * i as f32 / STEPS as f32 - 1.0);
            (header(x), overhead::front_edge(x))
        })
        .unzip();
    // Soft padding sags a little between its two edges.
    let row = |t: f32, sag: f32| -> Vec<Vec3> {
        front
            .iter()
            .zip(&back)
            .map(|(&f, &b)| f.lerp(b, t) + Vec3::NEG_Z * sag)
            .collect()
    };
    let mut mesh = MeshBuilder::new();
    mesh.loft_open(
        &[
            row(0.0, 0.0),
            row(0.12, 0.010),
            row(0.5, 0.014),
            row(0.9, 0.008),
            row(1.0, 0.0),
        ],
        Inside::ReverseWinding,
    );
    let mut prim = interior("Overhead/HeaderBand", COAMING_VINYL, mesh);
    prim.double_sided = true;
    prim
}
