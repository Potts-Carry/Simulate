//! Dial arbors, covers and hands behind the instrument glasses.
//! Heights are estimated from highlights and shadows in Z-4986.

use std::f32::consts::PI;

use glam::{DMat4, Vec3};

use super::{BEZEL_PROUD_M, FACE_RECESS_M, Opening};
use crate::mesh::{Inside, MeshBuilder, P38MeshPrim, P38PartRole, mat, part, row_centroid};

const OUT: Vec3 = Vec3::NEG_Y;

pub(super) fn details(frame: DMat4, openings: &[Opening]) -> [P38MeshPrim; 3] {
    let mut shields = MeshBuilder::new();
    let mut screws = MeshBuilder::new();
    let mut paint = MeshBuilder::new();
    for o in openings {
        let centre = o.at(BEZEL_PROUD_M - FACE_RECESS_M);
        let angle = match o.slot.as_str() {
            "flight_airspeed" | "flight_rate_of_climb" => {
                // The paired screw slots sit across the horizontal
                // diameter on the 586K-028 and the 1636-6A-A1.
                let (x, left, right) = if o.slot == "flight_airspeed" {
                    (0.00938, 1.24, 0.31)
                } else {
                    (0.01485, 0.63, -0.05)
                };
                flush_head(&mut shields, centre - Vec3::X * x, left);
                flush_head(&mut shields, centre + Vec3::X * x, right);
                continue;
            }
            "fuel_front" | "fuel_rear" => {
                // The 8DJ12LAF face screws sit directly inside L and R.
                flush_head(&mut shields, centre - Vec3::X * 0.00795, 1.93);
                flush_head(&mut shields, centre + Vec3::X * 0.00795, -0.08);
                continue;
            }
            "aux_suction" => {
                flush_head(&mut shields, centre - Vec3::X * 0.0097, 0.025);
                flush_head(&mut shields, centre + Vec3::X * 0.0097, -0.045);
                continue;
            }
            "aux_hydraulic_pressure" | "aux_hydraulic_system_pressure" => {
                // The E-3 pattern runs the two screws along the vertical
                // diameter between the legends and the scales.
                flush_head(&mut shields, centre + Vec3::Z * 0.00935, -0.33);
                flush_head(&mut shields, centre - Vec3::Z * 0.01962, 0.49);
                continue;
            }
            "engine_rpm_left" => 0.146,
            "engine_rpm_right" => -0.33,
            "engine_mp_left" | "engine_mp_right" => {
                manifold(&mut shields, &mut screws, centre);
                continue;
            }
            "engine_coolant_left" | "engine_coolant_right" => {
                chord(&mut shields, &mut screws, centre, o.dial_radius(), 0.236);
                continue;
            }
            "carburetor_air_temperature" => {
                chord(&mut shields, &mut screws, centre, o.dial_radius(), 0.194);
                carburetor(&mut paint, &mut shields, centre, o.dial_radius());
                continue;
            }
            _ => continue,
        };
        tachometer(&mut shields, &mut screws, centre, angle);
    }
    let piece = |name: &str, finish, mesh| {
        part(
            &format!("/P38g/CockpitInterior/InstrumentPanel/Spindles/{name}"),
            P38PartRole::CabinInterior,
            finish,
            frame,
            mesh,
        )
    };
    [
        piece("Shields", mat([0.013, 0.013, 0.014], 0.25, 0.38), shields),
        piece(
            "AirTemperatureHand",
            mat([0.834, 0.776, 0.58], 0.018, 0.54),
            paint,
        ),
        piece("Caps", mat([0.154, 0.15, 0.14], 0.76, 0.285), screws),
    ]
}

// The pressed disc obscures the hand root but doesn't rotate with it.
// TM 1-413 fig. 18 shows two ears. The slot and diamond hand agree
// better with the Weston 545. Neither establishes the maker of this pair.
fn tachometer(black: &mut MeshBuilder, metal: &mut MeshBuilder, c: Vec3, angle: f32) {
    black.revolve(
        c,
        OUT,
        &[
            [0.00220, 0.],
            [0.00220, 0.0041],
            [0.00226, 0.00437],
            [0.00226, 0.01195],
            [0.00246, 0.01205],
            [0.00263, 0.01195],
            [0.00269, 0.01161],
            [0.00269, 0.00657],
            [0.00283, 0.00632],
            [0.00297, 0.00622],
            [0.00297, 0.],
        ],
        40,
    );
    for sign in [-1., 1.] {
        let eye = c + Vec3::X * sign * 0.01435;
        black.casting(
            eye - Vec3::X * sign * 0.00141 + OUT * 0.00253,
            Vec3::X * 0.00352,
            Vec3::Z * 0.00259,
            OUT * 0.00038,
            0.00207,
        );
        black.revolve(
            eye,
            OUT,
            &[
                [0.00291, 0.],
                [0.00291, 0.00155],
                [0.00308, 0.0014],
                [0.00314, 0.00109],
                [0.00321, 0.],
            ],
            14,
        );
    }
    metal.revolve(
        c,
        OUT,
        &[
            [0.00297, 0.],
            [0.00297, 0.00539],
            [0.00335, 0.00555],
            [0.00358, 0.00555],
            [0.00358, 0.],
        ],
        32,
    );
    crown(metal, c, angle);
}

// Splitting the dome down a chord on either side leaves a real slot.
// A dark line painted on the head would disappear in the reflection.
fn crown(mesh: &mut MeshBuilder, c: Vec3, angle: f32) {
    let (sn, cs) = angle.sin_cos();
    let axis = Vec3::Z * cs - Vec3::X * sn;
    for side in [-1., 1.] {
        let across = OUT.cross(axis) * side;
        let cheek = |height: f32, r: f32| {
            let offset = (0.35 / r).asin();
            (0..=14)
                .map(|i| {
                    let a = offset + (PI - 2. * offset) * i as f32 / 14.;
                    let (s, t) = a.sin_cos();
                    c + (OUT * height + (axis * t + across * s) * r) * 0.001
                })
                .collect()
        };
        let rows = [
            cheek(3.58, 5.55),
            cheek(3.95, 5.46),
            cheek(4.32, 5.03),
            cheek(4.71, 4.12),
            cheek(5.04, 2.9),
            cheek(5.22, 1.69),
        ];
        mesh.loft(&rows, false, Inside::Axis);
        for (row, sign) in [(rows.first(), -1.), (rows.last(), 1.)] {
            if let Some(rim) = row
                && let Some(at) = row_centroid(row)
            {
                mesh.cast_face(rim, at, OUT * sign);
            }
        }
    }
}

// The D-9 illustration shows a round boss with a bright centre.
// Both rolled diameters are estimated against the 68 mm scale.
fn manifold(black: &mut MeshBuilder, metal: &mut MeshBuilder, c: Vec3) {
    black.revolve(
        c,
        OUT,
        &[
            [0.00184, 0.],
            [0.00184, 0.00304],
            [0.00207, 0.0031],
            [0.00232, 0.00294],
            [0.00251, 0.00249],
            [0.00251, 0.00202],
            [0.00225, 0.0018],
            [0.00225, 0.],
        ],
        18,
    );
    metal.revolve(
        c,
        OUT,
        &[
            [0.00221, 0.],
            [0.00221, 0.00169],
            [0.00255, 0.00177],
            [0.00284, 0.00148],
            [0.00298, 0.00108],
            [0.00304, 0.],
        ],
        16,
    );
}

// The three fan scales have a straight folded edge over the arbors.
// The chord sits lower on the A-23 than on the upper thermometer.
fn chord(black: &mut MeshBuilder, edge: &mut MeshBuilder, c: Vec3, r: f32, height: f32) {
    let radius = r - 0.00029;
    let drop = r * height;
    let arc = (drop / radius).acos();
    let lip = |h: f32| {
        (0..=38)
            .map(|i| {
                let (sn, cs) = (arc * (i as f32 / 19. - 1.)).sin_cos();
                c + (Vec3::X * sn - Vec3::Z * cs) * radius + OUT * h
            })
            .collect()
    };
    let rings = [lip(0.00226), lip(0.00289)];
    black.loft(&rings, false, Inside::Axis);
    for (ring, normal) in rings.iter().zip([-OUT, OUT]) {
        if let Some(m) = row_centroid(Some(ring)) {
            black.cast_face(ring, m, normal);
        }
    }
    let bead = c + OUT * 0.00261 - Vec3::Z * drop;
    let span = radius * arc.sin() - 0.00021;
    edge.revolve(
        bead,
        Vec3::X,
        &[[-span, 0.], [-span, 0.00041], [span, 0.00041], [span, 0.]],
        8,
    );
}

// Only the exposed section in Z-4986 constrains the angle. The single
// upper thermometer has no independent sender in the aircraft state.
fn carburetor(white: &mut MeshBuilder, black: &mut MeshBuilder, c: Vec3, r: f32) {
    let pivot = c - Vec3::Z * (0.48 * r);
    let (s, t) = 8.7_f32.to_radians().sin_cos();
    let arm = Vec3::X * s + Vec3::Z * t;
    let across = Vec3::X * t - Vec3::Z * s;
    let blade = |h: f32| {
        [
            [-0.024, 0.076],
            [-0.035, 0.89],
            [-0.021, 1.031],
            [0., 1.097],
            [0.021, 1.031],
            [0.035, 0.89],
            [0.024, 0.076],
        ]
        .map(|[x, z]| pivot + (arm * z + across * x) * r + OUT * h)
        .to_vec()
    };
    let sheet = [blade(0.00123), blade(0.00169)];
    white.loft(&sheet, false, Inside::Axis);
    for (ring, normal) in sheet.iter().zip([-OUT, OUT]) {
        if let Some(m) = row_centroid(Some(ring)) {
            white.cast_face(ring, m, normal);
        }
    }
    black.revolve(
        pivot,
        OUT,
        &[
            [0.00005, 0.],
            [0.00005, 0.00164],
            [0.00184, 0.00164],
            [0.00204, 0.00119],
            [0.00204, 0.],
        ],
        18,
    );
}

// The heads are nearly flush. A full-height panel screw would cross
// the balances and the lowest hand in a compound dial.
pub(super) fn flush_head(mesh: &mut MeshBuilder, centre: Vec3, angle: f32) {
    let (s, c) = angle.sin_cos();
    let u = Vec3::new(c, 0., s);
    let v = OUT.cross(u);
    mesh.revolve(
        centre,
        OUT,
        &[[0., 0.], [0., 0.00146], [0.00017, 0.00151], [0.00017, 0.]],
        12,
    );
    for sign in [-1., 1.] {
        let row = |z: f32, radius: f32| {
            (0..=6)
                .map(|i| {
                    let step = (0.000168 / radius).asin();
                    let (s, c) = (step + (PI - 2. * step) * i as f32 / 6.).sin_cos();
                    centre + OUT * z + (u * c + v * s * sign) * radius
                })
                .collect()
        };
        mesh.loft(
            &[row(0.00017, 0.00149), row(0.000366, 0.00121)],
            true,
            Inside::Axis,
        );
    }
}
