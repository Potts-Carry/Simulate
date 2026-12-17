//! Starboard light box. The cap and the end of the dimmer are seen
//! from both wings. The four toggles and the edge of the dark insert
//! are measured in Z-4972 and T.O. 01-75FB-1, fig. 8. Case depth, the
//! return on the cover and the brackets behind it are estimates.

use glam::{Mat3, Quat, Vec3};

use super::wall;
use crate::cockpit_placards::P38Placard;
use crate::mesh::{
    MeshBuilder, P38Material, P38MeshPrim, P38PartRole, fixed, mat, plate::punched_plate,
};

const CENTRE: Vec3 = Vec3::new(0.31721, 0.16887, 0.23280);
const OUT: Vec3 = Vec3::new(0.99736, 0.06321, -0.03581);
const FORE: Vec3 = Vec3::new(-0.06687, 0.99140, -0.11247);
const UP: Vec3 = Vec3::new(0.02840, 0.11457, 0.99301);
const N: Vec3 = Vec3::new(-OUT.x, -OUT.y, -OUT.z);
const ROWS: [f32; 4] = [14.6, -9.3, -28.7, -48.1];
const H: f32 = 68.25;
const D: f32 = 57.15;
pub(crate) const ENAMEL: P38Material = mat([0.259, 0.265, 0.213], 0.16, 0.425);
const CHROME: P38Material = mat([0.49, 0.479, 0.436], 0.83, 0.252);
const EBONITE: P38Material = mat([0.021, 0.019, 0.018], 0.025, 0.232);

fn at(depth: f32, forward: f32, height: f32) -> Vec3 {
    CENTRE + (OUT * depth + FORE * forward + UP * height) * 0.001
}

pub(super) fn outlet() -> (Vec3, Vec3) {
    (at(34., 0., -67.6), -UP)
}

pub(crate) fn legend() -> P38Placard {
    P38Placard {
        name: "Lights",
        text: "LITE",
        centre_m: at(-0.32, -16.2, 56.5).to_array(),
        right_m: (-FORE * 0.0165).to_array(),
        up_m: (UP * 0.0102).to_array(),
    }
}

fn housing(metal: &mut MeshBuilder) -> MeshBuilder {
    let mut body = MeshBuilder::new();
    body.casting(
        at((D + 3.2) * 0.5, 0., 0.),
        FORE * 0.0346,
        UP * 0.0676,
        OUT * ((D - 3.2) * 0.0005),
        0.0038,
    );
    body.casting(
        at(1.6, 0., 0.),
        FORE * 0.03556,
        UP * 0.06825,
        OUT * 0.0016,
        0.0036,
    );
    for hand in [-1., 1.] {
        metal.screw(at(32., hand * 26., 67.6), UP, 0.00265, 0.7 + hand);
        for h in [if hand < 0. { 41.5 } else { 63.2 }, 27.9, -62.7] {
            metal.screw(at(0., hand * 30.5, h), N, 0.00245, 0.27 * h * hand);
        }
        bridge(&mut body, hand);
    }
    body
}

// Collars follow the longeron. Running the web through to the lining
// would slice the tube and expose the web inside the window pocket.
fn bridge(body: &mut MeshBuilder, hand: f32) {
    let a = at(D, hand * 23., -11.);
    let rail = wall(1., a.y, 0.254, 0.015);
    body.revolve(
        rail,
        Vec3::Y,
        &[
            [-0.009, 0.00591],
            [-0.009, 0.0076],
            [-0.008, 0.0086],
            [0.008, 0.0086],
            [0.009, 0.0076],
            [0.009, 0.00591],
            [-0.009, 0.00591],
        ],
        26,
    );
    let top = rail - Vec3::X * 0.00775;
    let rib = |p: Vec3| {
        [
            p - Vec3::Y * 0.006 - Vec3::Z * 0.0018,
            p + Vec3::Y * 0.006 - Vec3::Z * 0.0018,
            p + Vec3::Y * 0.006 + Vec3::Z * 0.0018,
            p - Vec3::Y * 0.006 + Vec3::Z * 0.0018,
        ]
        .to_vec()
    };
    let rings = [rib(a - OUT * 0.0007), rib(top - Vec3::X * 0.011), rib(top)];
    body.loft(&rings, true, crate::mesh::Inside::Axis);
    body.casting(a, FORE * 0.0085, UP * 0.031, OUT * 0.0018, 0.002);
}

fn switch_plate(metal: &mut MeshBuilder) -> MeshBuilder {
    let outline = [
        [-0.0315, -0.0539],
        [-0.0315, 0.0195],
        [-0.0287, 0.0223],
        [0.0287, 0.0223],
        [0.0315, 0.0195],
        [0.0315, -0.0539],
        [0.0287, -0.0567],
        [-0.0287, -0.0567],
    ];
    let holes = ROWS.map(|h| ([0.0024, h * 0.001], 0.00445));
    let rotation = Quat::from_mat3(&Mat3::from_cols(-FORE, OUT, UP)).normalize();
    for y in [-26.6, 26.6] {
        for z in [-51.9, 17.4] {
            metal.screw(at(-1.6, y, z), N, 0.00235, y * 0.17 + z);
        }
    }
    punched_plate(&outline, 0.0008, &holes).placed(at(-0.8, 0., 0.), rotation)
}

fn toggles(metal: &mut MeshBuilder) -> MeshBuilder {
    let mut handles = MeshBuilder::new();
    let d = (N - FORE * 0.007 + UP * 0.036).normalize();
    for row in ROWS {
        let root = at(-1.6, -2.4, row);
        metal.tube(root - N * 0.0018, root + N * 0.0048, 0.0043, 0.0043, 20);
        metal.tube(root, root + N * 0.0007, 0.0077, 0.0077, 32);
        metal.tube(root + N * 0.0007, root + N * 0.00335, 0.0072, 0.00665, 6);
        let tip = root + N * 0.0034;
        handles.revolve(
            tip,
            d,
            &[
                [0., 0.],
                [0., 0.00215],
                [0.004, 0.00185],
                [0.009, 0.00185],
                [0.015, 0.00255],
                [0.018, 0.00285],
                [0.0198, 0.00245],
                [0.0206, 0.0015],
                [0.0208, 0.],
            ],
            16,
        );
    }
    handles
}

fn button(metal: &mut MeshBuilder) -> MeshBuilder {
    let base = at(14.77, -18.34, H - 0.65);
    metal.revolve(
        base,
        UP,
        &[
            [0., 0.],
            [0., 0.009],
            [0.00065, 0.009],
            [0.0013, 0.0084],
            [0.0015, 0.0076],
            [0.0015, 0.0069],
            [0.0008, 0.0064],
            [0.0008, 0.],
        ],
        24,
    );
    let mut push = MeshBuilder::new();
    push.revolve(
        base,
        UP,
        &[
            [0.0006, 0.],
            [0.0006, 0.00645],
            [0.0056, 0.00645],
            [0.0067, 0.006],
            [0.0074, 0.0051],
            [0.0078, 0.0037],
            [0.00826, 0.],
        ],
        28,
    );
    push
}

fn dimmer(metal: &mut MeshBuilder) -> MeshBuilder {
    let base = at(0., 17.05, 41.85);
    let mut cap = MeshBuilder::new();
    metal.tube(base, base + N * 0.0013, 0.014, 0.014, 32);
    metal.tube(base + N * 0.0013, base + N * 0.0034, 0.0128, 0.012, 8);
    cap.revolve(
        base,
        N,
        &[
            [0.0033, 0.],
            [0.0033, 0.0132],
            [0.0041, 0.0141],
            [0.006, 0.0141],
            [0.007, 0.0129],
            [0.008, 0.0112],
            [0.010, 0.0104],
            [0.022, 0.0104],
            [0.023, 0.0118],
            [0.023, 0.],
        ],
        44,
    );
    cap.fluted(base + N * 0.022, N, 0.0124, 0.0052, 42);
    metal.revolve(
        base,
        N,
        &[
            [0.0266, 0.],
            [0.0266, 0.0124],
            [0.0275, 0.0139],
            [0.0294, 0.0139],
            [0.0305, 0.0129],
            [0.0306, 0.0117],
            [0.0297, 0.0107],
            [0.0297, 0.],
        ],
        40,
    );
    cap.revolve(
        base,
        N,
        &[
            [0.0295, 0.],
            [0.0295, 0.0104],
            [0.0307, 0.0104],
            [0.032, 0.0092],
            [0.033, 0.0076],
            [0.0335, 0.0054],
            [0.0338, 0.0028],
            [0.0338, 0.],
        ],
        36,
    );
    cap
}

pub(super) fn prims() -> Vec<P38MeshPrim> {
    let mut metal = MeshBuilder::new();
    [
        ("LightingBox/Case", ENAMEL, housing(&mut metal)),
        (
            "LightingBox/Plate",
            mat([0.019, 0.021, 0.024], 0.19, 0.45),
            switch_plate(&mut metal),
        ),
        ("LightingBox/Handles", CHROME, toggles(&mut metal)),
        ("LightingBox/Dimmer", EBONITE, dimmer(&mut metal)),
        (
            "LightingButton",
            mat([0.43, 0.39, 0.30], 0.015, 0.25),
            button(&mut metal),
        ),
        ("LightingBox/Fittings", CHROME, metal),
    ]
    .into_iter()
    .map(|(name, m, b)| {
        fixed(
            &format!("/P38g/CockpitInterior/{name}"),
            P38PartRole::CabinInterior,
            m,
            b,
        )
    })
    .collect()
}
