//! External wing hardware for the P-38G-13-LO:
//! - Streamlined airfoil-section inner drop-tank shackle pylons & sway braces,
//! - Kollsman L-shaped heated pitot-static mast and stepped probe head,
//! - Wingtip navigation lights (port red, starboard green) & upper formation lights,
//! - Under-wing recessed Grimes retractable landing light well & housing,
//! - Streamlined vertical-fin beacon fairings.

use glam::{DMat4, Vec3};

use crate::mesh::{
    Inside, MeshBuilder, P38Material, P38MeshPrim, P38PartRole, aerofoil, fixed, glowing, part,
};
use crate::stations::{
    BOOM_X, CHROME_OLEO, GEAR_ALUMINIUM, GUNMETAL, NEUTRAL_GRAY, PANEL_BLACK, WHEEL_WELL_ZINC,
    wing_surface_point,
};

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
    let p_tip = wing_surface_point(-6.35, 0.22, false);

    // Oval riveted wing mounting flange plate flush to the port lower wing skin.
    flange.ellipsoid(
        p_tip + Vec3::new(0.0, -0.012, -0.002),
        Vec3::new(0.026, 0.062, 0.007),
        14,
        6,
    );
    // Streamlined airfoil-section vertical mast dropping 21 cm under the port outer wing.
    let sections: Vec<Vec<Vec3>> = [
        (0.010_f32, 0.072_f32, 0.011_f32),
        (-0.100, 0.058, 0.0085),
        (-0.210, 0.046, 0.0068),
    ]
    .into_iter()
    .map(|(dz, chord, half_t)| {
        aerofoil(
            Vec3::new(p_tip.x, p_tip.y + 0.022, p_tip.z + dz),
            Vec3::new(0.0, -chord, 0.0),
            Vec3::new(half_t, 0.0, 0.0),
        )
    })
    .collect();
    mast.loft(&sections, true, Inside::Axis);

    // Streamlined elbow bullet fairing and stepped Kollsman heated pitot-static head.
    let head_z = p_tip.z - 0.212;
    let axis = Vec3::new(p_tip.x, 0.0, head_z);
    mast.revolve(
        axis,
        Vec3::Y,
        &[
            [p_tip.y - 0.048, 0.0],
            [p_tip.y - 0.040, 0.0075],
            [p_tip.y - 0.020, 0.0115],
            [p_tip.y + 0.024, 0.0115],
            [p_tip.y + 0.032, 0.0085],
            [p_tip.y + 0.220, 0.0082],
            [p_tip.y + 0.232, 0.0068],
            [p_tip.y + 0.355, 0.0056],
            [p_tip.y + 0.362, 0.0044],
            [p_tip.y + 0.362, 0.0022],
            [p_tip.y + 0.340, 0.0022],
        ],
        18,
    );
    // Static port collar ring & rear heater-cable gland.
    flange.tube(
        Vec3::new(p_tip.x, p_tip.y + 0.160, head_z),
        Vec3::new(p_tip.x, p_tip.y + 0.172, head_z),
        0.0088,
        0.0088,
        14,
    );
    flange.tube(
        Vec3::new(p_tip.x, p_tip.y - 0.056, head_z),
        Vec3::new(p_tip.x, p_tip.y - 0.044, head_z),
        0.0045,
        0.0055,
        10,
    );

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
