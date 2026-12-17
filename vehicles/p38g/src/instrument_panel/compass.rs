//! B-16 on its projecting bracket. The Army-Navy catalogue gives the
//! AN5733-1 envelope and window. The lower two screw heads fix the front
//! plane in the left-wing and Z-4986 photographs. The base, concealed
//! cheeks and levelling relative to the aircraft are inferred.

use glam::{DMat4, DVec3, Vec3};

use super::{COVER_GLASS, FRONT_Y_M, Opening, dial_face, panel_frame, ring};
use crate::cockpit_placards::P38Placard;
use crate::cockpit_reservation::p38g_cockpit_contract;
use crate::mesh::{Inside, MeshBuilder, P38Material, P38MeshPrim, P38PartRole, mat, part};

pub(super) const SLOT: &str = "magnetic_compass";
pub(crate) const PLATE_FINISH: P38Material = mat([0.026, 0.027, 0.032], 0.18, 0.57);
pub(crate) const RIM_FINISH: P38Material = mat([0.047, 0.048, 0.05], 0.31, 0.43);
const MM: f32 = 0.001;
const N: Vec3 = Vec3::NEG_Y;
const X: Vec3 = Vec3::X;
const Z: Vec3 = Vec3::Z;
const HALF_PITCH: f32 = 31.4325;

// Board axes. The assembly stands upright, independent of the plate rake.
// The slotted screw heads sit about 0.8 mm above this datum.
fn mount() -> DMat4 {
    let rake = p38g_cockpit_contract().main_instrument_panel.tilt_deg;
    DMat4::from_translation(DVec3::new(0.14345, f64::from(FRONT_Y_M) - 0.1434, 0.1252))
        * DMat4::from_rotation_x(f64::from(rake).to_radians())
}

#[derive(Default)]
struct Finish {
    shell: MeshBuilder,
    rim: MeshBuilder,
    black: MeshBuilder,
    glass: MeshBuilder,
    screws: MeshBuilder,
}

pub(super) fn hardware(board: DMat4, o: &Opening) -> Vec<P38MeshPrim> {
    let frame = board * mount();
    let face = frame * DMat4::from_translation(-o.at(0.).as_dvec3());
    let mut t = Finish::default();
    stand(&mut t, o);
    mask(&mut t);
    cap(&mut t);
    plate(&mut t);
    let mut parts = vec![dial_face(face, o)];
    for (name, material, mesh) in [
        ("Bracket", PLATE_FINISH, t.shell),
        ("Case", RIM_FINISH, t.rim),
        ("Return", mat([0.009, 0.008, 0.007], 0.12, 0.39), t.black),
        ("Screws", mat([0.36, 0.335, 0.288], 0.73, 0.28), t.screws),
        ("CoverGlass", COVER_GLASS, t.glass),
    ] {
        let role = if name == "CoverGlass" {
            P38PartRole::CabinGlass
        } else {
            P38PartRole::CabinInterior
        };
        let mut p = part(
            &format!("/P38g/CockpitInterior/InstrumentPanel/Compass/{name}"),
            role,
            material,
            frame,
            mesh,
        );
        p.double_sided = true;
        parts.push(p);
    }
    parts
}

fn p(x: f32, z: f32, depth: f32) -> Vec3 {
    (X * x + Z * z + N * depth) * MM
}

fn rounded(v: Vec3, power: i32) -> Vec3 {
    v / (v.x.abs().powi(power) + v.z.abs().powi(power)).powf(1. / power as f32)
}

// The bent top and bottom edges project past the screws. The rear end
// meets the mounting feet on the sloped board, clear of the nearby rims.
fn stand(t: &mut Finish, o: &Opening) {
    let exterior = |depth: f32, inset: f32| {
        ring(Vec3::ZERO, 1.)
            .into_iter()
            .map(|v| {
                let v = rounded(v, 18);
                let h = 45.5 + 9.0 * (1. - v.x * v.x) * v.z.abs().powi(6);
                p(v.x * (48.3 - inset), v.z * (h - inset), depth)
            })
            .collect::<Vec<_>>()
    };
    let rear = |depth: f32, extra: f32| {
        ring(Vec3::ZERO, 1.)
            .into_iter()
            .map(|v| {
                let v = rounded(v, 10);
                // Clip the outboard shoulder beneath the rolled board edging.
                let mut pos = o.at(depth * MM) + v * MM * (42. + extra);
                pos.z -= v.z.max(0.) * (pos.x - 0.171).max(0.) * 0.55;
                mount().inverse().transform_point3(pos.as_dvec3()).as_vec3()
            })
            .collect::<Vec<_>>()
    };
    let inside = Inside::Point(Vec3::Y * 0.060);
    let square = |d, half: f32| {
        ring(Vec3::ZERO, 1.)
            .into_iter()
            .map(|v| p(0., 0., d) + rounded(v, 16) * half)
            .collect()
    };
    t.shell.loft_open(
        &[
            rear(0., 2.6),
            rear(1.65, 2.6),
            rear(2.2, 0.),
            exterior(-23., 0.),
            exterior(-2.1, 0.),
            exterior(-1.38, 0.1),
            exterior(-1.1, 0.38),
            square(-1.1, 0.04196),
            square(-1.42, 0.04165),
        ],
        inside,
    );
    t.black.loft_open(
        &[square(-1.42, 0.04165), ring(p(0., 0., -1.42), 0.04098)],
        inside,
    );
    t.rim.loft_open(
        &[
            exterior(-2.8, 0.),
            exterior(-2.1, -0.15),
            exterior(-1.38, 0.1),
        ],
        inside,
    );
    stand_hardware(t, o);
}

fn stand_hardware(t: &mut Finish, o: &Opening) {
    for s in [-1., 1.] {
        for z in [-HALF_PITCH, HALF_PITCH] {
            let at = p(s * HALF_PITCH, z, -1.38);
            t.black.revolve(
                at,
                N,
                &[
                    [0., 0.0041],
                    [0.0011, 0.0039],
                    [0.0012, 0.0027],
                    [0., 0.0026],
                ],
                24,
            );
            t.screws.screw(at + N * 0.00097, N, 0.00293, s * z * 0.13);
        }
        let foot = o.at(0.00165) + p(s * 32., -48., 0.);
        let base = mount().inverse().as_mat4();
        let centre = base.transform_point3(foot);
        let up = base.transform_vector3(Z);
        let axis = base.transform_vector3(N);
        t.shell
            .casting(centre, X * 0.0106, up * 0.0085, axis * 0.00165, 0.0015);
        t.screws
            .screw(centre + axis * 0.00165, axis, 0.0028, s * 0.89);
    }
}

fn mask(t: &mut Finish) {
    // The glass is inset in a rounded rectangle. The outer fasteners
    // and the type plate are outside the glass.
    let aperture = |d: f32, delta: f32| {
        ring(Vec3::ZERO, 1.)
            .into_iter()
            .map(|v| {
                let s = rounded(v, 7);
                p((25.4 + delta) * s.x, (18.26 + delta) * s.z, d)
            })
            .collect::<Vec<_>>()
    };
    let inside = Inside::Point(Vec3::Y * 0.063);
    t.rim.loft_open(
        &[
            ring(p(0., 0., -5.35), 0.0408),
            ring(p(0., 0., -0.65), 0.04127),
            ring(p(0., 0., -0.32), 0.0412),
            ring(Vec3::ZERO, 0.04086),
            aperture(0., 0.6),
            aperture(-0.36, 0.12),
        ],
        inside,
    );
    t.black.loft_open(
        &[
            aperture(-0.36, 0.12),
            aperture(-0.68, 0.),
            aperture(-3.99, 0.32),
        ],
        inside,
    );
    let mut lens = aperture(-1.02, 0.);
    lens.pop();
    t.glass.polygon(&lens, N);
    for s in [-1., 1.] {
        for (x, z) in [(19.6, 30.4), (33.1, 13.3), (34.4, -8.2), (24.2, -25.6)] {
            t.rim.screw(p(x * s, z, 0.), N, 0.00261, z * 0.074 * s);
        }
        let at = p(12.7 * s, 32., 0.);
        t.black.tube(at, at + N * 0.00027, 0.00333, 0.0031, 24);
        t.screws.screw(at + N * 0.00023, N, 0.00276, s * 0.68);
        t.black.tube(
            p(15. * s, 27.65, 0.),
            p(15. * s, 27.65, 0.2),
            0.00118,
            0.00091,
            16,
        );
    }
}

fn cap(t: &mut Finish) {
    let top = p(0., 32.6, 0.);
    t.black.revolve(
        top,
        N,
        &[
            [0., 0.00675],
            [0.0007, 0.00665],
            [0.001, 0.00635],
            [0.001, 0.00546],
            [0., 0.0053],
        ],
        40,
    );
    t.rim.revolve(
        top,
        N,
        &[
            [0., 0.0055],
            [0.0044, 0.0055],
            [0.0048, 0.00517],
            [0.0051, 0.0045],
            [0.00494, 0.004],
            [0.00494, 0.0001],
        ],
        48,
    );
    for i in 0..48 {
        let (s, c) = (std::f32::consts::TAU * i as f32 / 48.).sin_cos();
        let edge = top + (s * X + c * Z) * 0.00553;
        t.rim
            .tube(edge + N * 0.0012, edge + N * 0.00448, 0.00014, 0.00013, 6);
    }
    t.screws.casting(
        p(0., 18.93, 0.09),
        X * 0.0228,
        Z * 0.00067,
        N * 0.00026,
        0.00017,
    );
}

fn plate(t: &mut Finish) {
    let arc = |d, radius: f32| {
        (0..=44)
            .map(|i| {
                let x = i as f32 - 22.;
                p(x, -(radius * radius - x * x).sqrt(), d)
            })
            .collect()
    };
    let upper = |d| (0..=44).map(|i| p(i as f32 - 22., -19.6, d)).collect();
    let inner = Inside::Point(Vec3::Y * 0.06);
    t.shell.loft_open(
        &[upper(0.), upper(0.82), arc(0.82, 41.18), arc(0., 41.18)],
        inner,
    );
    t.screws.loft_open(
        &[arc(0.82, 40.32), arc(1.04, 40.76), arc(0.8, 41.26)],
        inner,
    );
    for s in [-1., 1.] {
        t.screws.tube(
            p(22. * s, -19.6, 0.8),
            p(22. * s, -34.7, 0.8),
            0.00037,
            0.00037,
            8,
        );
        let at = p(s * 14.63, -28.7, 0.82);
        t.black.tube(at, at + N * 0.00032, 0.003, 0.00283, 24);
        t.rim.screw(at + N * 0.00028, N, 0.00229, s * 0.52);
    }
}

pub(crate) fn legends(out: &mut Vec<P38Placard>) {
    let f = panel_frame() * mount();
    // Representative B-16 plate. A serial number cannot be recovered.
    for (name, text, x, z, d, w, h) in [
        (
            "PanelCompassType",
            "A.C. U.S. ARMY\nTYPE B-16",
            0.,
            -25.5,
            0.90,
            22.9,
            7.45,
        ),
        ("PanelCompassNS", "N-S", -12.6, 23.96, 0.08, 6.71, 2.51),
        ("PanelCompassEW", "E-W", 12.6, 23.96, 0.08, 6.71, 2.51),
    ] {
        out.push(P38Placard {
            name,
            text,
            centre_m: f
                .transform_point3(p(x, z, d).as_dvec3())
                .as_vec3()
                .to_array(),
            right_m: (X * w * 0.0005).to_array(),
            up_m: (Z * h * 0.0005).to_array(),
        });
    }
}
