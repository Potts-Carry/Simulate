//! Relief on the faces with no simulated hand. The recesses, stepped
//! lips and fan-shaped windows are estimates from the board of 43-2285.
//! Fixed ink lives in the instrument pack alongside the working dials.

use glam::{DMat4, Vec3};

use super::{BEZEL_PROUD_M, EMPTY_INSTRUMENT, FACE_RECESS_M, Opening};
use crate::mesh::{MeshBuilder, P38MeshPrim, P38PartRole, mat, part};

const X: Vec3 = Vec3::X;
const Z: Vec3 = Vec3::Z;
const OUT: Vec3 = Vec3::NEG_Y;

#[derive(Default)]
struct Trim {
    edge: MeshBuilder,
    shadow: MeshBuilder,
    paint: MeshBuilder,
}

pub(super) fn details(frame: DMat4, openings: &[Opening]) -> [P38MeshPrim; 5] {
    let mut trim = Trim::default();
    let mut screws = MeshBuilder::new();
    let mut slots = MeshBuilder::new();

    for o in openings {
        super::fittings::add_relief(&mut screws, &mut slots, o);
        if o.instrument != EMPTY_INSTRUMENT {
            continue;
        }
        let c = o.at(BEZEL_PROUD_M - FACE_RECESS_M);
        let r = o.dial_radius();
        match o.slot.as_str() {
            "dual_indicator_lower" | "ammeter" => fixed_meter(&mut trim, c, r),
            "dual_indicator_right" => twin(&mut trim, c, r),
            "carburetor_air_temperature" => thermometer(&mut trim.shadow, &mut trim.edge, c, r),
            _ => {}
        }
    }
    super::fittings::board_hardware(&mut screws, &mut slots);
    let detail = |name: &str, material, mesh| {
        part(
            &format!("/P38g/CockpitInterior/InstrumentPanel/{name}"),
            P38PartRole::CabinInterior,
            material,
            frame,
            mesh,
        )
    };
    [
        detail(
            "CaseMarkings",
            mat([0.24, 0.215, 0.17], 0.61, 0.42),
            trim.edge,
        ),
        detail(
            "ScaleMasks",
            mat([0.021, 0.021, 0.021], 0.12, 0.66),
            trim.shadow,
        ),
        detail(
            "ScaleEnamel",
            mat([0.82, 0.732, 0.52], 0.015, 0.58),
            trim.paint,
        ),
        detail("Screws", mat([0.096, 0.093, 0.083], 0.74, 0.3), screws),
        detail("Slots", mat([0.009, 0.009, 0.01], 0., 0.89), slots),
    ]
}

fn socket(black: &mut MeshBuilder, metal: &mut MeshBuilder, c: Vec3, size: f32) {
    black.revolve(
        c,
        OUT,
        &[
            [0., size * 1.18],
            [0.001, size * 1.12],
            [0.00135, size * 0.99],
            [0.00135, size * 0.51],
            [0.0005, size * 0.47],
            [0.0005, 0.],
        ],
        30,
    );
    metal.revolve(
        c,
        OUT,
        &[
            [0.0006, size * 0.43],
            [0.0014, size * 0.46],
            [0.00155, size * 0.35],
            [0.00155, size * 0.25],
            [0.00075, size * 0.25],
        ],
        24,
    );
}

// The same eccentric spindle, scale and shaft recur on both sides of
// Z-4986. Their units and senders are not readable. Keep both blades
// on the observed stops and out of the simulated gauge channels.
fn fixed_meter(t: &mut Trim, c: Vec3, r: f32) {
    let p = |x: f32, y: f32, h: f32| c + (X * x - Z * y) * r + OUT * h;
    let pivot = p(-0.012, 0.612, 0.);
    socket(&mut t.shadow, &mut t.edge, pivot, r * 0.126);
    let mut lip = vec![];
    for i in 0..=34 {
        let a = (i as f32 / 34. - 0.5) * 1.94;
        let x = 0.818 * a.sin();
        let y = 0.612 - 0.818 * a.cos();
        let b = p(x, y, 0.00061);
        if let Some(&last) = lip.last() {
            let dz = OUT * 0.00061;
            t.shadow.polygon(&[last, b, b - dz, last - dz], Z);
        }
        lip.push(b);
    }
    t.edge.conduit(&lip, 0.00024, 8);
    let a = p(-0.132, -0.579, 0.00172);
    let b = pivot + OUT * 0.00172;
    let axis = (a - b).normalize();
    let across = OUT.cross(axis);
    t.shadow.casting(
        a.lerp(b, 0.48),
        axis * 0.55 * a.distance(b),
        across * r * 0.059,
        OUT * 0.00018,
        0.00012,
    );
    t.paint.casting(
        a.lerp(b, 0.47) + OUT * 0.00023,
        axis * 0.49 * a.distance(b),
        across * r * 0.046,
        OUT * 0.000068,
        0.00005,
    );
    t.paint.casting(
        b + axis * r * 0.245 + OUT * 0.00024,
        across * r * 0.098,
        axis * r * 0.045,
        OUT * 0.000072,
        0.00005,
    );
    t.shadow
        .tube(b + OUT * 0.00017, b + OUT * 0.00082, 0.00302, 0.00276, 32);
    t.edge.screw(b + OUT * 0.000815, OUT, 0.00187, 0.32);
}

// Trace the raised details against the etched silhouette in both wing
// and frontal views. The small centre bezel stands off its black insert.
fn twin(t: &mut Trim, c: Vec3, r: f32) {
    let p = |x: f32, y: f32, h: f32| c + (X * x - Z * y) * r + OUT * h;
    let rim = (0..=48)
        .map(|j| {
            let (s, k) = (std::f32::consts::TAU * j as f32 / 48.).sin_cos();
            p(-0.087 + 0.084 * s, -0.029 + 0.151 * k, 0.00069)
        })
        .collect::<Vec<_>>();
    t.shadow.polygon(&rim, OUT);
    t.edge.conduit(&rim, 0.00025, 8);
    for sign in [-1., 1.] {
        let base = p(-0.087 + 0.694 * sign, -0.166, 0.);
        t.edge
            .tube(base, base + OUT * 0.00089, 0.00142, 0.00132, 20);
        t.paint.tube(
            base + OUT * 0.00088,
            base + OUT * 0.00102,
            0.00096,
            0.00092,
            20,
        );
    }
    socket(&mut t.shadow, &mut t.edge, p(0.117, 0.595, 0.), r * 0.052);
}

fn thermometer(shadow: &mut MeshBuilder, edge: &mut MeshBuilder, c: Vec3, r: f32) {
    let arc = |radius: f32, depth: f32| {
        (0..=40)
            .map(|i| {
                let a = (i as f32 / 40. - 0.5) * 1.82;
                let (s, cos) = a.sin_cos();
                c + ((X * s + Z * cos) * radius - Z * 0.43) * r + OUT * depth
            })
            .collect::<Vec<_>>()
    };
    let upper = arc(0.777, 0.00096);
    for edge in upper.windows(2) {
        if let &[a, b] = edge {
            shadow.polygon(&[a, b, b - OUT * 0.00096, a - OUT * 0.00096], Z);
        }
    }
    edge.conduit(&upper, 0.00025, 8);
}
