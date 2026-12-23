//! Flight-deck side consoles (nosewheel steering wheel, oxygen regulators, communication
//! boxes, map lights, and headsets) and the stowed sun visors.

use glam::Vec3;

use super::shell::lining;
use super::{
    BRUSHED_STEEL, CADMIUM, COAMING_VINYL, CONSOLE_SLATE, LAMP_WARM, SUN_VISOR_GLASS, interior,
};
use crate::cabin_contract::{FLIGHT_DECK_FLOOR_WL_IN, WINDSCREEN_HEADER_WL_IN};
use crate::drawing::station_to_m;
use crate::faceplate::{Bank, FACEPLATE_BLACK, Face, PanelKit};
use crate::fuselage::fuselage_theta_for_wl;
use crate::mesh::{MeshBuilder, Wp3dMeshPrim, centroid_glass_prim};

/// Inboard face of the side consoles, inches from the centreline.
const CONSOLE_FACE_BL_IN: f32 = 42.6;
/// Top of the side consoles, inches.
const CONSOLE_TOP_WL_IN: f32 = 155.0;

/// Builds all side consoles and visors.
pub(super) fn prims() -> Vec<Wp3dMeshPrim> {
    let mut out = side_consoles();
    out.extend(sun_visors());
    out
}

fn side_consoles() -> Vec<Wp3dMeshPrim> {
    let mut body = MeshBuilder::new();
    let mut metal = MeshBuilder::new();
    let mut dark = MeshBuilder::new();
    let mut warm = MeshBuilder::new();
    let mut kit = PanelKit::default();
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
        kit.bank(inboard, [-13.0 * side, 0.0], [13.0, 9.0], Bank::Breakers);
        kit.bank(inboard, [0.0, 0.0], [12.0, 9.0], Bank::Meters);
        kit.bank(inboard, [13.0 * side, 0.0], [13.0, 9.0], Bank::Breakers);
        add_lamp_and_headset(side, &mut metal, &mut dark, &mut warm);
    }
    build_nosewheel_tiller(&mut dark, &mut metal);
    let mut out = vec![
        interior("SideConsoles/Body", CONSOLE_SLATE, body),
        interior("SideConsoles/Hardware", CADMIUM, metal),
        interior("SideConsoles/TillerAndHeadsets", COAMING_VINYL, dark),
        interior("SideConsoles/MapLamps", LAMP_WARM, warm),
    ];
    out.extend(kit.into_prims("/Wp3d/FlightDeck/SideConsoles/", FACEPLATE_BLACK));
    out
}

/// Gooseneck map light on the sidewall and a headset hung on the lining behind the side window.
fn add_lamp_and_headset(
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

    let (hook, _) = lining(269.0, fuselage_theta_for_wl(269.0, 187.0, side));
    metal.tube(hook, hook + Vec3::X * inward * 0.070, 0.004, 0.004, 8);
    let hang = hook + Vec3::X * inward * 0.062;
    let band: Vec<Vec3> = (0..=14_u32)
        .map(|i| {
            let a = std::f32::consts::PI * i as f32 / 14.0;
            hang + Vec3::new(0.0, 0.078 * a.cos(), -0.086 + 0.080 * a.sin())
        })
        .collect();
    dark.conduit(&band, 0.0065, 8);
    for ear in [-0.078_f32, 0.078] {
        dark.ellipsoid(
            hang + Vec3::new(0.0, ear, -0.118),
            Vec3::new(0.030, 0.021, 0.040),
            16,
            10,
        );
    }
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

/// Tinted visors folded up against the windshield header, clear of the crew's view.
fn sun_visors() -> Vec<Wp3dMeshPrim> {
    let mut rail = MeshBuilder::new();
    let mut visor = MeshBuilder::new();
    for side in [-1.0_f32, 1.0] {
        let a = station_to_m(206.6, side * 18.6, WINDSCREEN_HEADER_WL_IN - 0.4);
        let b = station_to_m(213.6, side * 32.0, WINDSCREEN_HEADER_WL_IN - 2.6);
        rail.tube(a, b, 0.0045, 0.0045, 10);
        let along = (b - a) * 0.5;
        let back = Vec3::new(0.0, -0.98, 0.20);
        visor.slab(
            (a + b) * 0.5 + back * 0.050,
            along * 0.92,
            back * 0.045,
            along.cross(back).normalize_or(Vec3::Z) * 0.0014,
        );
    }
    vec![
        interior("Windscreen/SunVisorRails", BRUSHED_STEEL, rail),
        centroid_glass_prim(
            "/Wp3d/FlightDeck/Windscreen/SunVisorsCoverGlass",
            SUN_VISOR_GLASS,
            visor,
        ),
    ]
}
