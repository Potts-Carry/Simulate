//! USAAF Type N-3A/N-3B illuminated reflector gunsight and compact machined mounting
//! cradle bolted to the forward rail of `/P38g/Canopy/ArmorGlassFrame/Shelf`.
//!
//! Historical basis:
//! - Early P-38F/G-13-LO fighters mounted the N-3/N-3A/N-3B reflector sight at `FS 118`
//!   (`T.O. 01-75FG-2` arm 118) ahead of the internal flat bulletproof windshield, with
//!   a 45 deg aft-tilted ~1/8 in optical combiner glass projecting the collimated reticle
//!   back to the pilot's eye (`WL 34.0`).
//! - The 7-hole lightening shelf and cheeks seen in Lockheed photograph `Z-4986` are
//!   already modelled in [`crate::canopy_frames::windscreen`] (`/P38g/Canopy/ArmorGlassFrame/Shelf`);
//!   this module models only the compact machined gunsight cradle, N-3B optical body,
//!   knurled clamp fittings, and 45 deg tilted rounded-top combiner plate above that shelf.
//! - Exact collimator barrel step dimensions, yoke bevels, and crash-pad thickness are
//!   visual estimates from museum N-3A/N-3B artifacts and P-38F/G cockpit photographs.

use std::f32::consts::PI;

use glam::Vec3;

use crate::cockpit_reservation::CockpitInteriorContract;
use crate::mesh::{Inside, MeshBuilder, P38Material, P38MeshPrim, P38PartRole, fixed, mat};

/// Smooth machined bare-aluminium cradle bracket.
const FRAME_ALUMINIUM: P38Material = mat([0.52, 0.53, 0.54], 0.84, 0.34);
/// Matte black wrinkle-enamel optical housing of the USAAF N-3A/N-3B gunsight.
const SIGHT_BLACK: P38Material = mat([0.024, 0.025, 0.028], 0.14, 0.62);
/// Machined steel / dull-nickel thumbscrews, knurled caps, and clamping fasteners.
const SIGHT_FITTING: P38Material = mat([0.44, 0.44, 0.42], 0.86, 0.26);
/// Coated optical beam-splitter combiner glass (~3.2 mm plate, low reflection tint).
const COMBINER_GLASS: P38Material = P38Material {
    diffuse_rgb: [0.58, 0.78, 0.72],
    emissive_rgb: [0.01, 0.02, 0.02],
    metallic: 0.06,
    roughness: 0.04,
    opacity: 0.24,
};

/// Top surface of `/P38g/Canopy/ArmorGlassFrame/Shelf` (`BASE.z = 0.656`, `1.6 mm` plate).
const SHELF_TOP_Z_M: f32 = 0.658;
/// Forward edge of `/P38g/Canopy/ArmorGlassFrame/Shelf` (`0.467 + 0.063 = 0.530 m`).
const SHELF_FWD_Y_M: f32 = 0.530;

pub(super) fn prims(contract: &CockpitInteriorContract) -> Vec<P38MeshPrim> {
    let mount = contract.reflector_gunsight_mount;
    let y = mount.center_m[1];
    let tilt_rad = mount.tilt_deg.to_radians();

    let frame = build_mounting_cradle(y);
    let (head, fittings) = build_n3b_sight_body(y, tilt_rad);
    let combiner = build_combiner_plate(y, tilt_rad);
    let condenser = build_condenser_lens(y);

    vec![
        fixed(
            "/P38g/CockpitInterior/GunsightFrame",
            P38PartRole::CabinInterior,
            FRAME_ALUMINIUM,
            frame,
        ),
        fixed(
            "/P38g/CockpitInterior/GunsightHead",
            P38PartRole::CabinInterior,
            SIGHT_BLACK,
            head,
        ),
        fixed(
            "/P38g/CockpitInterior/GunsightFittings",
            P38PartRole::CabinInterior,
            SIGHT_FITTING,
            fittings,
        ),
        fixed(
            "/P38g/CockpitInterior/GunsightCondenser",
            P38PartRole::CabinInterior,
            COMBINER_GLASS,
            condenser,
        ),
        fixed(
            mount.prim_path,
            P38PartRole::CabinInterior,
            COMBINER_GLASS,
            combiner,
        ),
    ]
}

fn build_mounting_cradle(y: f32) -> MeshBuilder {
    let mut frame = MeshBuilder::new();
    // Base saddle bolted strictly on top of ArmorGlassFrame/Shelf's forward lip,
    // clearing InstrumentHood/Hem (`z <= 0.6525`) and the instrument board crown.
    let y_mid = 0.5 * (SHELF_FWD_Y_M - 0.004 + y + 0.026);
    let half_y = 0.5 * ((y + 0.026) - (SHELF_FWD_Y_M - 0.004));
    frame.casting(
        Vec3::new(0.0, y_mid, SHELF_TOP_Z_M + 0.003),
        Vec3::X * 0.056,
        Vec3::Y * half_y,
        Vec3::Z * 0.003,
        0.004,
    );
    // Four slotted anchor screws seating the saddle onto the shelf lip.
    for sx in [-0.044_f32, 0.044] {
        for sy in [SHELF_FWD_Y_M + 0.002, y + 0.018] {
            frame.screw(
                Vec3::new(sx, sy, SHELF_TOP_Z_M + 0.006),
                Vec3::Z,
                0.0032,
                0.6,
            );
        }
    }
    // Twin side cradle cheeks rising from the saddle to support the collimator trunnions.
    for side in [-1.0_f32, 1.0] {
        frame.casting(
            Vec3::new(side * 0.044, y, SHELF_TOP_Z_M + 0.026),
            Vec3::X * 0.0035,
            Vec3::Y * 0.020,
            Vec3::Z * 0.022,
            0.004,
        );
        // Trunnion boss gripping the collimator collar at `z = 0.700`.
        frame.tube(
            Vec3::new(side * 0.038, y, 0.700),
            Vec3::new(side * 0.051, y, 0.700),
            0.0085,
            0.0080,
            18,
        );
    }
    // Split horizontal clamp band hugging the lower collimator barrel.
    frame.revolve(
        Vec3::new(0.0, y, 0.700),
        Vec3::Z,
        &[
            [-0.007, 0.0365],
            [-0.007, 0.0410],
            [0.007, 0.0410],
            [0.007, 0.0365],
        ],
        36,
    );
    frame
}

fn build_n3b_sight_body(y: f32, tilt_rad: f32) -> (MeshBuilder, MeshBuilder) {
    let mut head = MeshBuilder::new();
    let mut fittings = MeshBuilder::new();

    // 1. Revolved USAAF N-3A/N-3B lamp housing, collimator barrel, and stepped lens bezel.
    head.revolve(
        Vec3::new(0.0, y, 0.0),
        Vec3::Z,
        &[
            [0.664, 0.0],
            [0.664, 0.022],
            [0.667, 0.025],
            [0.690, 0.025],
            [0.693, 0.035],
            [0.720, 0.037],
            [0.723, 0.041],
            [0.734, 0.041],
            [0.736, 0.038],
            [0.736, 0.033],
            [0.728, 0.033],
            [0.728, 0.0],
        ],
        40,
    );
    // Bright knurled bottom lamp-holder access cap + inner condenser lens retainer ring.
    fittings.fluted(Vec3::new(0.0, y, 0.660), Vec3::Z, 0.020, 0.005, 18);
    fittings.revolve(
        Vec3::new(0.0, y, 0.730),
        Vec3::Z,
        &[
            [-0.001, 0.0332],
            [0.002, 0.0332],
            [0.002, 0.0312],
            [-0.001, 0.0312],
        ],
        36,
    );
    // Starboard electrical dimmer/rheostat boss & knurled intensity dial.
    head.tube(
        Vec3::new(0.022, y - 0.006, 0.679),
        Vec3::new(0.044, y - 0.006, 0.679),
        0.011,
        0.010,
        20,
    );
    fittings.fluted(
        Vec3::new(0.044, y - 0.006, 0.679),
        Vec3::X,
        0.0085,
        0.007,
        16,
    );
    // Boresight clamp screws on the bracket trunnions.
    for side in [-1.0_f32, 1.0] {
        fittings.fluted(
            Vec3::new(side * 0.051, y, 0.700),
            Vec3::X * side,
            0.0062,
            0.005,
            12,
        );
    }

    // 2. Twin angled combiner-glass yoke clamp arms + knurled thumbscrews + crash pad.
    add_combiner_yoke(&mut head, &mut fittings, y, tilt_rad);
    (head, fittings)
}

fn add_combiner_yoke(head: &mut MeshBuilder, fittings: &mut MeshBuilder, y: f32, tilt_rad: f32) {
    let centre = Vec3::new(0.0, y, 0.766);
    let up = Vec3::new(0.0, -tilt_rad.sin(), tilt_rad.cos());
    let normal = Vec3::new(0.0, tilt_rad.cos(), tilt_rad.sin());
    for side in [-1.0_f32, 1.0] {
        // Vertical riser leg from upper collimator rim to combiner clamp pivot.
        let base = Vec3::new(side * 0.0415, y + 0.012, 0.728);
        let mid = centre + Vec3::X * (side * 0.0425) - up * 0.014;
        head.tube(base, mid, 0.0052, 0.0046, 14);
        // Angled side channel jaw gripping the combiner glass edge along `up`.
        head.casting(
            centre + Vec3::X * (side * 0.0425) - up * 0.004,
            Vec3::X * 0.0038,
            up * 0.032,
            normal * 0.0058,
            0.0018,
        );
        // Knurled thumbscrew clamping each combiner-glass cheek.
        let knob = centre + Vec3::X * (side * 0.0465) - up * 0.004;
        fittings.fluted(knob, Vec3::X * side, 0.0068, 0.0055, 16);
    }
    // Aft rubber/leather brow crash-pad arc along the pilot-facing rim of the sight barrel.
    let pad_pts: Vec<Vec3> = (0..=12)
        .map(|i| {
            let a = -0.38 * PI + (0.76 * PI) * (i as f32 / 12.0);
            Vec3::new(0.043 * a.sin(), y - 0.043 * a.cos(), 0.729)
        })
        .collect();
    head.conduit(&pad_pts, 0.0062, 12);
}

fn build_combiner_plate(y: f32, tilt_rad: f32) -> MeshBuilder {
    let mut glass = MeshBuilder::new();
    // Vertically centred near pilot design_eyepoint_m (`z ≈ 0.7746 m`), spanning
    // `z ≈ 0.741..0.802 m`, `x = -0.0405..+0.0405 m`.
    let centre = Vec3::new(0.0, y, 0.768);
    // Optical law: vertical beam (+Z) reflects aft (-Y) off a 45 deg plate whose top
    // tilts aft (`up = (0, -sin, cos)`) and whose pilot-facing underside normal is `-normal`.
    let up = Vec3::new(0.0, -tilt_rad.sin(), tilt_rad.cos());
    let normal = Vec3::new(0.0, tilt_rad.cos(), tilt_rad.sin());
    let half_w = 0.0405_f32;
    let bot_s = -0.038_f32;
    let arch_s = 0.008_f32;
    let half_t = 0.0016_f32;

    // Rounded-top optical combiner silhouette (rectangular lower cheeks + smooth upper arch).
    let mut outline: Vec<(f32, f32)> = vec![(-half_w, bot_s), (half_w, bot_s)];
    const ARC_STEPS: usize = 20;
    for i in 0..=ARC_STEPS {
        let a = PI * (i as f32 / ARC_STEPS as f32);
        outline.push((half_w * a.cos(), arch_s + half_w * a.sin()));
    }
    let front: Vec<Vec3> = outline
        .iter()
        .map(|&(u, v)| centre + Vec3::X * u + up * v + normal * half_t)
        .collect();
    let rear: Vec<Vec3> = outline
        .iter()
        .map(|&(u, v)| centre + Vec3::X * u + up * v - normal * half_t)
        .collect();

    glass.loft(&[rear.clone(), front.clone()], false, Inside::Axis);
    glass.polygon(&front, normal);
    glass.polygon(&rear, -normal);
    glass
}

fn build_condenser_lens(y: f32) -> MeshBuilder {
    let mut lens = MeshBuilder::new();
    // Convex optical condenser lens seated inside the horizontal upper collimator bezel.
    lens.revolve(
        Vec3::new(0.0, y, 0.7285),
        Vec3::Z,
        &[
            [0.0, 0.0315],
            [0.0022, 0.0240],
            [0.0034, 0.0120],
            [0.0038, 0.0],
        ],
        32,
    );
    lens
}
