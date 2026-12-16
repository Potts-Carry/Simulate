//! The two wing photographs constrain the cap plane by the central
//! aperture, the eight windows and two enamel dots. The outline and
//! ribbed handwheel follow the Aro examples in Hangar Thirteen's A-12
//! comparison. Manufacturer, hidden fittings and hose route are inferred.

mod cover;
mod hose;
mod wheel;
use super::{
    GRIP_BLACK, GRIP_WORN, Inside, KNOB_IVORY, MeshBuilder, P38Material, P38MeshPrim, P38PartRole,
    Vec3, X, Y, Z, fixed, mat,
};
use glam::Quat;

const CAP: Vec3 = Vec3::new(0.0238, 0.5987, -0.0633);
const PADDLE: Vec3 = Vec3::new(0.07145, 0.5698, -0.0731);

fn orientation() -> Quat {
    Quat::from_rotation_y(2.1_f32.to_radians())
        * Quat::from_rotation_x(11.2_f32.to_radians())
        * Quat::from_rotation_z(-157_f32.to_radians())
}

pub(super) fn prims() -> Vec<P38MeshPrim> {
    let mut body = MeshBuilder::new();
    let mut cast = MeshBuilder::new();
    let mut screws = MeshBuilder::new();
    let mut edges = MeshBuilder::new();
    let mut crown = MeshBuilder::new();
    let mut hose = MeshBuilder::new();
    housing(&mut body, &mut cast);
    wheel::build(&mut crown, &mut body, &mut screws, &mut edges);
    let tab = diluter(&mut cast, &mut screws);
    hose::socket(&mut cast, &mut body, &mut screws);
    hose::feed(&mut hose, &mut body, &mut screws);
    let rubber = mat([0.141, 0.116, 0.082], 0., 0.68);
    let oxide = mat([0.143, 0.022, 0.014], 0.31, 0.33);
    let casting = mat([0.049, 0.042, 0.033], 0.67, 0.35);
    let mut parts = cover::prims(&mut screws);
    parts.extend([
        part("Regulator", GRIP_WORN, body),
        part("Couplings", casting, cast),
        part("Bypass", oxide, crown),
        part(
            "WheelCrests",
            mat([0.116, 0.078, 0.061], 0.78, 0.325),
            edges,
        ),
        part("Diluter", KNOB_IVORY, tab),
        part("Studs", super::WORN_STEEL, screws),
        part("RegulatorHose", rubber, hose),
    ]);
    parts
}

fn part(name: &str, finish: P38Material, b: MeshBuilder) -> P38MeshPrim {
    fixed(
        &format!("/P38g/CockpitInterior/Pedestal/{name}"),
        P38PartRole::CabinInterior,
        finish,
        b,
    )
}

fn housing(shell: &mut MeshBuilder, cast: &mut MeshBuilder) {
    let n = orientation() * Z;
    skirt(cast, n);
    cast.revolve(
        CAP,
        n,
        &[
            [-0.052, 0.],
            [-0.052, 0.036],
            [-0.050, 0.039],
            [-0.047, 0.040],
            [-0.044, 0.040],
            [-0.043, 0.039],
            [-0.041, 0.039],
            [-0.040, 0.040],
            [-0.016, 0.041],
            [-0.014, 0.043],
            [-0.010, 0.043],
            [-0.009, 0.041],
            [-0.009, 0.],
        ],
        64,
    );
    shell.revolve(
        CAP,
        n,
        &[
            [-0.0095, 0.],
            [-0.0095, 0.0415],
            [-0.009, 0.0425],
            [-0.004, 0.0425],
            [-0.003, 0.0421],
            [-0.00274, 0.0415],
            [-0.00274, 0.0228],
            [-0.0032, 0.0224],
            [-0.008, 0.0224],
            [-0.008, 0.],
        ],
        72,
    );
}

fn diluter(cast: &mut MeshBuilder, screws: &mut MeshBuilder) -> MeshBuilder {
    let pot = Vec3::new(0.0565, 0.558, -0.098);
    let axis = Vec3::new(0.66, -0.751, 0.).normalize();
    let lateral = Z.cross(axis);
    cast.tube(pot - axis * 0.020, pot - axis * 0.006, 0.012, 0.011, 6);
    cast.revolve(
        pot,
        axis,
        &[
            [-0.009, 0.],
            [-0.009, 0.008],
            [-0.003, 0.009],
            [0., 0.009],
            [0.002, 0.007],
            [0.002, 0.],
        ],
        32,
    );
    screws.screw(pot + axis * 0.002, axis, 0.004, 0.9);
    let pivot = pot - axis * 0.003;
    cast.tube(
        pivot - lateral * 0.010,
        pivot + lateral * 0.012,
        0.0065,
        0.0065,
        18,
    );
    screws.screw(pivot + lateral * 0.012, lateral, 0.0043, 0.41);
    let start = pivot + lateral * 0.010;
    let up = (PADDLE - start).normalize();
    let side = up.cross(Vec3::new(0.17, -1., 0.26)).normalize();
    let normal = side.cross(up);
    screws.tube(start, PADDLE - up * 0.0075, 0.0034, 0.0024, 20);
    screws.tube(
        PADDLE - up * 0.0145,
        PADDLE - up * 0.010,
        0.0031,
        0.0041,
        20,
    );
    let mut tab = MeshBuilder::new();
    let rows = [
        (-0.0131, 0.0038, 0.0024),
        (-0.0121, 0.0054, 0.0035),
        (-0.007, 0.0088, 0.0046),
        (-0.001, 0.0105, 0.0048),
        (0.0045, 0.0104, 0.0048),
        (0.009, 0.0085, 0.0044),
        (0.012, 0.0048, 0.0036),
        (0.0129, 0.0028, 0.0022),
    ]
    .map(|(h, w, t)| {
        (0..20)
            .map(|i| {
                let (s, c) = (std::f32::consts::TAU * i as f32 / 20.).sin_cos();
                PADDLE + up * h + side * (w * c) + normal * (t * s)
            })
            .collect()
    });
    tab.loft(&rows, true, Inside::Axis);
    tab
}

// The casting sits at the rake of the cap. A straight skirt under
// the sloping flange leaves a flat seat on the transverse ledge.
fn skirt(cast: &mut MeshBuilder, n: Vec3) {
    let centre = CAP - n * 0.052;
    let up = n.cross(X).normalize();
    let right = up.cross(n);
    cast.revolve(
        centre,
        n,
        &[
            [-0.0036, 0.0265],
            [-0.0036, 0.0348],
            [-0.003, 0.0353],
            [-0.0007, 0.0353],
            [0., 0.0347],
            [0., 0.0265],
            [-0.0036, 0.0265],
        ],
        56,
    );
    let rows = [
        (0.027, 0.),
        (0.027, -0.0048),
        (0.024, -0.006),
        (0.0245, -0.008),
        (0.0245, -0.133),
    ]
    .map(|(r, d)| {
        (0..48)
            .map(|i| {
                let (s, c) = (i as f32 * std::f32::consts::TAU / 48.).sin_cos();
                let mut p = centre + (right * c + up * s) * r;
                if d < -0.1 {
                    p.z = d;
                    p
                } else {
                    p + n * d
                }
            })
            .collect()
    });
    cast.loft(&rows, true, Inside::Axis);
}
