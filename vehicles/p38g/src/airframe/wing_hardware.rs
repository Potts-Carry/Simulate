//! External wing hardware for the P-38G-13-LO:
//! - Streamlined airfoil-section inner drop-tank shackle pylons & sway braces,
//! - Kollsman L-shaped heated pitot-static mast and stepped probe head,
//! - Wingtip navigation lights (port red, starboard green) & upper formation lights,
//! - Under-wing recessed Grimes retractable landing light well & housing,
//! - Streamlined vertical-fin beacon fairings.

use glam::{DMat4, Vec3};

use crate::drawing::INCH_M;
use crate::mesh::{
    Inside, MeshBuilder, P38Material, P38MeshPrim, P38PartRole, aerofoil, fixed, glowing, part,
};
use crate::stations::{
    BOOM_X, CHROME_OLEO, GEAR_ALUMINIUM, GUNMETAL, NEUTRAL_GRAY, PANEL_BLACK, WHEEL_WELL_ZINC,
    wing_station, wing_surface_point,
};

/// Exact span station of the Kollsman Type D-2 pitot-static head from AAF Materiel Center
/// Memorandum Report `FS-M-19-1492-A` (P-38G `42-12690`, 22 Oct 1942): `87 in` inboard of
/// the `312 in` left wingtip (`WS 225 in = -5.715 m`).
pub(crate) const PITOT_WS_M: f32 = -225.0 * INCH_M;
/// Static-port aft offset from the local wing leading edge at `WS 225` (`28 in`, `FS-M-19-1492-A`).
pub(crate) const PITOT_STATIC_AFT_LE_M: f32 = 28.0 * INCH_M;
/// Vertical drop of the Type D-2 probe axis below the lower wing skin (`14-1/4 in`, `FS-M-19-1492-A`).
pub(crate) const PITOT_DROP_BELOW_SKIN_M: f32 = 14.25 * INCH_M;
/// Total-pressure tip offset ahead of the static holes on the Kollsman Type D-2 head (`4.5 in`, estimate).
const PITOT_TIP_AHEAD_STATIC_M: f32 = 4.5 * INCH_M;
/// Streamlined mast vertical axis aft of the static holes (`3.5 in`, estimate).
const PITOT_MAST_AFT_STATIC_M: f32 = 3.5 * INCH_M;

/// Returns `(pitot_tip_model_m, static_ports_model_m)` in aircraft model coordinates
/// (`+X` right, `+Y` forward, `+Z` up) per `FS-M-19-1492-A`.
pub(crate) fn pitot_and_static_model_m() -> (Vec3, Vec3) {
    let (lead_y, trail_y, ..) = wing_station(PITOT_WS_M);
    let chord = (lead_y - trail_y).max(0.05);
    let static_y = lead_y - PITOT_STATIC_AFT_LE_M;
    let u_static = ((lead_y - static_y) / chord).clamp(0.05, 0.90);
    let skin = wing_surface_point(PITOT_WS_M, u_static, false);
    let head_z = skin.z - PITOT_DROP_BELOW_SKIN_M;
    (
        Vec3::new(PITOT_WS_M, static_y + PITOT_TIP_AHEAD_STATIC_M, head_z),
        Vec3::new(PITOT_WS_M, static_y, head_z),
    )
}

pub(super) fn build_wing_hardware(prims: &mut Vec<P38MeshPrim>) {
    build_drop_tank_pylons(prims);
    build_kollsman_pitot_mast(prims);
    build_wingtip_and_formation_lights(prims);
    build_retractable_landing_light(prims);
    build_fin_beacons(prims);
}

fn build_drop_tank_pylons(prims: &mut Vec<P38MeshPrim>) {
    let mut pylons = MeshBuilder::new();
    let mut shackles = MeshBuilder::new();

    for side in [-1.0_f32, 1.0] {
        let px = side * 1.46;
        let p_lo = wing_surface_point(px, 0.34, false);
        // Streamlined airfoil-section Lockheed shackle pylon lofted downward from wing skin.
        let sections: Vec<Vec<Vec3>> = [
            (0.020_f32, 0.64_f32, 0.042_f32),
            (-0.045, 0.58, 0.036),
            (-0.120, 0.50, 0.030),
            (-0.155, 0.42, 0.022),
        ]
        .into_iter()
        .map(|(dz, chord, half_t)| {
            aerofoil(
                Vec3::new(px, p_lo.y + 0.28 + dz * 0.15, p_lo.z + dz),
                Vec3::new(0.0, -chord, 0.0),
                Vec3::new(half_t, 0.0, 0.0),
            )
        })
        .collect();
        pylons.loft(&sections, true, Inside::Axis);

        // Twin sway-brace pads and central bomb/tank shackle hook recess on the pylon sole.
        for dy in [-0.14_f32, 0.12] {
            for sx in [-1.0_f32, 1.0] {
                let foot = Vec3::new(px + sx * 0.048, p_lo.y + dy, p_lo.z - 0.160);
                shackles.tube(
                    Vec3::new(px + sx * 0.020, p_lo.y + dy, p_lo.z - 0.132),
                    foot,
                    0.008,
                    0.006,
                    10,
                );
                shackles.slab(
                    foot - Vec3::Z * 0.004,
                    Vec3::X * 0.015,
                    Vec3::Y * 0.018,
                    Vec3::Z * 0.005,
                );
            }
        }
        shackles.slab(
            Vec3::new(px, p_lo.y - 0.01, p_lo.z - 0.156),
            Vec3::X * 0.014,
            Vec3::Y * 0.095,
            Vec3::Z * 0.008,
        );
    }

    prims.push(fixed(
        "/P38g/Wing/InnerPylons",
        P38PartRole::WingStrut,
        NEUTRAL_GRAY,
        pylons,
    ));
    prims.push(fixed(
        "/P38g/Wing/InnerPylonShackles",
        P38PartRole::WingStrut,
        GUNMETAL,
        shackles,
    ));
}

fn build_kollsman_pitot_mast(prims: &mut Vec<P38MeshPrim>) {
    let mut mast = MeshBuilder::new();
    let mut flange = MeshBuilder::new();
    let (pitot_tip, static_pos) = pitot_and_static_model_m();
    let (lead_y, trail_y, ..) = wing_station(PITOT_WS_M);
    let chord = (lead_y - trail_y).max(0.05);
    let mast_y = static_pos.y - PITOT_MAST_AFT_STATIC_M;
    let u_mast = ((lead_y - mast_y) / chord).clamp(0.05, 0.90);
    let p_root = wing_surface_point(PITOT_WS_M, u_mast, false);
    let head_z = pitot_tip.z;
    let drop = (p_root.z - head_z).max(0.15);

    // Oval riveted mounting flange plate seated flush on the port lower wing skin at WS 225.
    flange.ellipsoid(
        p_root + Vec3::new(0.0, 0.0, -0.002),
        Vec3::new(0.028, 0.068, 0.007),
        16,
        6,
    );
    // Streamlined flat-sided Kollsman Type D-2 vertical mast dropping 14-1/4 in below skin.
    let sections: Vec<Vec<Vec3>> = [
        (0.010_f32, 0.078_f32, 0.011_f32),
        (-0.45 * drop, 0.064, 0.0088),
        (-drop + 0.004, 0.050, 0.0072),
    ]
    .into_iter()
    .map(|(dz, chord_m, half_t)| {
        aerofoil(
            Vec3::new(PITOT_WS_M, mast_y + 0.42 * chord_m, p_root.z + dz),
            Vec3::new(0.0, -chord_m, 0.0),
            Vec3::new(half_t, 0.0, 0.0),
        )
    })
    .collect();
    mast.loft(&sections, true, Inside::Axis);
    add_pitot_head_and_ports(&mut mast, &mut flange, pitot_tip, static_pos, mast_y);

    prims.push(fixed(
        "/P38g/Wing/PitotMast",
        P38PartRole::WingStrut,
        CHROME_OLEO,
        mast,
    ));
    prims.push(fixed(
        "/P38g/Wing/PitotFlange",
        P38PartRole::WingStrut,
        GUNMETAL,
        flange,
    ));
}

fn add_pitot_head_and_ports(
    mast: &mut MeshBuilder,
    flange: &mut MeshBuilder,
    pitot_tip: Vec3,
    static_pos: Vec3,
    mast_y: f32,
) {
    let head_z = pitot_tip.z;
    let axis = Vec3::new(PITOT_WS_M, 0.0, head_z);
    let tip_y = pitot_tip.y;
    // Streamlined elbow bullet fairing and stepped Kollsman Type D-2 heated pitot-static head.
    mast.revolve(
        axis,
        Vec3::Y,
        &[
            [mast_y - 0.052, 0.0],
            [mast_y - 0.044, 0.0075],
            [mast_y - 0.022, 0.0115],
            [mast_y + 0.026, 0.0115],
            [mast_y + 0.036, 0.0088],
            [static_pos.y + 0.020, 0.0082],
            [static_pos.y + 0.036, 0.0068],
            [tip_y - 0.007, 0.0058],
            [tip_y, 0.0046],
            [tip_y, 0.0022],
            [tip_y - 0.024, 0.0022],
        ],
        18,
    );
    // Static-port collar ring centred at exact `FS-M-19-1492-A` static station (`28 in` aft of LE).
    flange.tube(
        Vec3::new(PITOT_WS_M, static_pos.y - 0.007, head_z),
        Vec3::new(PITOT_WS_M, static_pos.y + 0.007, head_z),
        0.0088,
        0.0088,
        14,
    );
    // Rear heater-cable gland behind the streamlined elbow.
    flange.tube(
        Vec3::new(PITOT_WS_M, mast_y - 0.062, head_z),
        Vec3::new(PITOT_WS_M, mast_y - 0.048, head_z),
        0.0045,
        0.0055,
        10,
    );
}

fn build_wingtip_and_formation_lights(prims: &mut Vec<P38MeshPrim>) {
    let mut hardware = MeshBuilder::new();
    let mut port_red = MeshBuilder::new();
    let mut stbd_green = MeshBuilder::new();
    let mut form_lenses = MeshBuilder::new();

    for (side, lens_mesh) in [(-1.0_f32, &mut port_red), (1.0_f32, &mut stbd_green)] {
        let wx = side * 7.78;
        let p_up = wing_surface_point(wx, 0.28, true);
        let p_lo = wing_surface_point(wx, 0.28, false);
        let centre = p_up.lerp(p_lo, 0.5) + Vec3::X * (side * 0.032);
        // Brushed aluminium teardrop base fairing seated on the wingtip shoulder.
        hardware.ellipsoid(
            centre - Vec3::new(side * 0.012, 0.025, 0.0),
            Vec3::new(0.028, 0.095, 0.028),
            16,
            8,
        );
        // Sculpted red (port) / green (starboard) navigation light dome lens.
        lens_mesh.ellipsoid(
            centre + Vec3::new(side * 0.016, 0.015, 0.0),
            Vec3::new(0.024, 0.055, 0.022),
            16,
            8,
        );
        // Upper wingtip formation light retainer bezel and flush clear/amber lens.
        let fx = side * 7.12;
        let p_form = wing_surface_point(fx, 0.36, true);
        hardware.tube(
            p_form - Vec3::Z * 0.002,
            p_form + Vec3::Z * 0.007,
            0.028,
            0.024,
            16,
        );
        form_lenses.ellipsoid(
            p_form + Vec3::Z * 0.005,
            Vec3::new(0.019, 0.024, 0.009),
            14,
            6,
        );
    }

    let formation_mat = P38Material {
        diffuse_rgb: [0.82, 0.88, 0.96],
        emissive_rgb: [0.30, 0.42, 0.65],
        metallic: 0.05,
        roughness: 0.14,
        opacity: 0.92,
    };
    prims.push(fixed(
        "/P38g/Wing/NavLightHardware",
        P38PartRole::WingStrut,
        GEAR_ALUMINIUM,
        hardware,
    ));
    prims.push(fixed(
        "/P38g/Lights/NavLightPort",
        P38PartRole::CabinExterior,
        glowing([0.92, 0.12, 0.08], [1.6, 0.10, 0.06]),
        port_red,
    ));
    prims.push(fixed(
        "/P38g/Lights/NavLightStarboard",
        P38PartRole::CabinExterior,
        glowing([0.10, 0.82, 0.30], [0.08, 1.4, 0.35]),
        stbd_green,
    ));
    prims.push(fixed(
        "/P38g/Lights/FormationLights",
        P38PartRole::CabinExterior,
        formation_mat,
        form_lenses,
    ));
}

fn build_retractable_landing_light(prims: &mut Vec<P38MeshPrim>) {
    let p_well = wing_surface_point(-4.15, 0.24, false);
    let mut bezel = MeshBuilder::new();
    let mut well = MeshBuilder::new();
    bezel.revolve(
        p_well,
        Vec3::NEG_Z,
        &[
            [-0.006, 0.118],
            [0.005, 0.118],
            [0.008, 0.106],
            [0.002, 0.098],
            [-0.040, 0.098],
        ],
        24,
    );
    well.revolve(p_well, Vec3::NEG_Z, &[[-0.036, 0.096], [-0.036, 0.0]], 20);
    prims.push(fixed(
        "/P38g/Wing/LandingLightWell",
        P38PartRole::WingStrut,
        WHEEL_WELL_ZINC,
        bezel,
    ));
    prims.push(fixed(
        "/P38g/Wing/LandingLightCavity",
        P38PartRole::WingStrut,
        PANEL_BLACK,
        well,
    ));
    build_landing_light_lamp(prims, p_well);
}

fn build_landing_light_lamp(prims: &mut Vec<P38MeshPrim>, p_well: Vec3) {
    let rest = DMat4::from_translation((p_well + Vec3::new(0.0, 0.04, -0.005)).as_dvec3());
    let mut bucket = MeshBuilder::new();
    bucket.revolve(
        Vec3::new(0.0, 0.0, -0.055),
        Vec3::Y,
        &[
            [-0.095, 0.0],
            [-0.088, 0.036],
            [-0.055, 0.068],
            [-0.010, 0.084],
            [0.010, 0.084],
            [0.012, 0.076],
            [-0.006, 0.074],
        ],
        24,
    );
    bucket.slab(
        Vec3::new(0.0, -0.035, -0.010),
        Vec3::X * 0.034,
        Vec3::Y * 0.040,
        Vec3::Z * 0.010,
    );
    prims.push(part(
        "/P38g/Lights/LandingLightHousing",
        P38PartRole::GearStruts,
        GEAR_ALUMINIUM,
        rest,
        bucket,
    ));
    let mut lens = MeshBuilder::new();
    lens.revolve(
        Vec3::new(0.0, 0.0, -0.055),
        Vec3::Y,
        &[[0.002, 0.073], [0.012, 0.068], [0.018, 0.044], [0.020, 0.0]],
        24,
    );
    prims.push(part(
        "/P38g/Lights/LandingLight",
        P38PartRole::LandingLight,
        glowing([0.98, 0.95, 0.84], [2.4, 2.2, 1.8]),
        rest,
        lens,
    ));
}

fn build_fin_beacons(prims: &mut Vec<P38MeshPrim>) {
    let mut bases = MeshBuilder::new();
    let mut beacon = MeshBuilder::new();
    for side in [-1.0_f32, 1.0] {
        let bx = side * BOOM_X;
        bases.ellipsoid(
            Vec3::new(bx, -7.24, 1.848),
            Vec3::new(0.030, 0.064, 0.020),
            14,
            6,
        );
        beacon.ellipsoid(
            Vec3::new(bx, -7.24, 1.868),
            Vec3::new(0.024, 0.046, 0.024),
            14,
            8,
        );
    }
    prims.push(fixed(
        "/P38g/Lights/FinBeaconBases",
        P38PartRole::CabinExterior,
        GEAR_ALUMINIUM,
        bases,
    ));
    prims.push(fixed(
        "/P38g/Lights/FinBeacons",
        P38PartRole::BeaconLight,
        glowing([0.95, 0.15, 0.10], [2.2, 0.16, 0.08]),
        beacon,
    ));
}
