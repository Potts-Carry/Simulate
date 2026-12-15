//! Tricycle landing gear (`T.O. 01-75F-1`): nose and main oleo struts, wheels and wells,
//! placed at the AN 01-75F-2 axle stations.

use glam::{DMat4, DVec3, Vec3};

mod legs;
pub(crate) mod motion;
use crate::drawing::{
    FRL_Z_M, INCH_M, MAIN_AXLE_BELOW_FRL_STATIC_IN, MAIN_AXLE_FS_IN, MAIN_TREAD_IN,
    NOSE_AXLE_BELOW_FRL_STATIC_IN, NOSE_AXLE_FS_IN, NOSE_Y_M,
};
use crate::mesh::{MeshBuilder, P38MeshPrim, P38PartRole, circle_segments, part};
use crate::stations::{GEAR_ALUMINIUM, TIRE_RUBBER};
use motion::Leg;

/// Nose axle: centre of the dashed nose tyre on the AN 01-75F-2 side view.
const NOSE_AXLE_Y: f32 = NOSE_Y_M - NOSE_AXLE_FS_IN * INCH_M;
/// Main axle: centre of the dashed main tyre on the AN 01-75F-2 side view.
const MAIN_AXLE_Y: f32 = NOSE_Y_M - MAIN_AXLE_FS_IN * INCH_M;
/// Main axle height at the static oleo: `54.575 in` below the fuselage reference line
/// (AN 01-75F-2 front view).
const MAIN_AXLE_Z: f32 = FRL_Z_M - MAIN_AXLE_BELOW_FRL_STATIC_IN * INCH_M;
/// Nose axle height at the static oleo: `69.970 in` below the fuselage reference line
/// (AN 01-75F-2 side view). With the `11.6 in` and `15.3 in` static rolling radii the
/// nose tyre stands `11.7 in` lower than the mains, so the airframe sits nose-up on the
/// drawing's `5°33'46"` static ground line.
const NOSE_AXLE_Z: f32 = FRL_Z_M - NOSE_AXLE_BELOW_FRL_STATIC_IN * INCH_M;
/// Main and nose tyres: `36 in` and `27 in` (AN 01-75F-2).
const MAIN_TYRE_DIAMETER_IN: f32 = 36.0;
const NOSE_TYRE_DIAMETER_IN: f32 = 27.0;
/// Nose tyre section width: the 27 in Type I (smooth contour) tyre is `9.75 in` wide
/// inflated (Goodyear Aviation data book, Type I table, which also gives the `11.6 in`
/// loaded radius the drawing calls out).
const NOSE_TYRE_HALF_WIDTH_M: f32 = 0.5 * 9.75 * INCH_M;
/// Main tyre section width. No table found lists the 36 in Type I tyre; it is taken at
/// the 27 in tyre's proportions (`9.75 x 36 / 27 = 13.0 in`). The 339th FS photograph
/// of 43-2239 fits `13.2 in`.
const MAIN_TYRE_HALF_WIDTH_M: f32 = 0.5 * 13.0 * INCH_M;
/// Main tyre centre off the ship centreline: half the `198 in` tread.
const MAIN_HALF_TREAD_M: f32 = 0.5 * MAIN_TREAD_IN * INCH_M;

/// A continuous bend over the shoulder with a turned boss at the axle.
/// The fork sweeps outboard before descending to leave the tyre free to spin.
fn nose_fork(mesh: &mut MeshBuilder, top: Vec3, axle: Vec3, x: f32) {
    let end = axle + Vec3::X * x;
    let corner = Vec3::new(x, top.y, top.z);
    let bend = corner.lerp(end, 0.36);
    let mut path: Vec<_> = (0..=16)
        .map(|i| {
            let t = i as f32 / 16.0;
            top.lerp(corner, t).lerp(corner.lerp(bend, t), t)
        })
        .collect();
    path.push(end);
    crate::cockpit_controls::sweep(mesh, &path, 0.031, Vec3::Y, 20);
    mesh.tube(
        top - Vec3::Z * 0.024,
        top + Vec3::Z * 0.023,
        0.045,
        0.043,
        20,
    );
    mesh.tube(
        end - Vec3::X * 0.034,
        end + Vec3::X * 0.033,
        0.044,
        0.044,
        24,
    );
    mesh.tube(
        end - Vec3::X * 0.041,
        end - Vec3::X * 0.034,
        0.029,
        0.029,
        20,
    );
    mesh.tube(
        end - Vec3::X * 0.052,
        end - Vec3::X * 0.041,
        0.019,
        0.019,
        6,
    );
    mesh.tube(end, axle + Vec3::X * 0.02, 0.028, 0.028, 20);
}

pub(crate) fn build_nose_gear(prims: &mut Vec<P38MeshPrim>) {
    let leg = Leg::nose();
    legs::build(prims, leg);
    append_wheel_and_hub(
        prims,
        "/P38g/Gear/NoseWheel",
        P38PartRole::NoseWheel,
        leg.axle.as_dvec3(),
        0.5 * NOSE_TYRE_DIAMETER_IN * INCH_M,
        NOSE_TYRE_HALF_WIDTH_M,
    );
}

pub(crate) fn build_main_gear(prims: &mut Vec<P38MeshPrim>) {
    for (side, role) in [
        (-1.0, P38PartRole::WheelLeft),
        (1.0, P38PartRole::WheelRight),
    ] {
        let leg = Leg::main(side);
        legs::build(prims, leg);
        append_wheel_and_hub(
            prims,
            &format!("/P38g/Gear/{}", leg.wheel),
            role,
            leg.axle.as_dvec3(),
            0.5 * MAIN_TYRE_DIAMETER_IN * INCH_M,
            MAIN_TYRE_HALF_WIDTH_M,
        );
    }
}

fn append_wheel_and_hub(
    prims: &mut Vec<P38MeshPrim>,
    path: &str,
    role: P38PartRole,
    center: DVec3,
    radius: f32,
    half_width: f32,
) {
    let mut tire = MeshBuilder::new();
    // The tyre bulges beyond the rim and rolls into the tread. The relative
    // shoulder and rim profiles are visual estimates from the 43-2239 photo
    // (USMC 127-GR-8-72001), holding the drawing's axle and overall diameter.
    let segments = circle_segments(radius).next_multiple_of(4);
    let section = |profile: &[[f32; 2]]| {
        profile
            .iter()
            .map(|[x, r]| [x * half_width, r * radius])
            .collect::<Vec<_>>()
    };
    let mut rubber = section(TYRE_SECTION);
    if role == P38PartRole::NoseWheel {
        // Keep the drawing diameter at the crown of each block.
        for [x, r] in &mut rubber {
            if *r < radius * 0.9 {
                continue;
            }
            let side = x.abs() / half_width;
            *r -= 0.005 * ((0.89 - side) / 0.16).clamp(0.0, 1.0);
        }
    } else {
        main_tread(&mut rubber, half_width, radius);
    }
    tire.revolve(Vec3::ZERO, Vec3::X, &rubber, segments);
    let rest = DMat4::from_translation(center);
    prims.push(part(path, role, TIRE_RUBBER, rest, tire));

    if role == P38PartRole::NoseWheel {
        let tread = diamond_tread(radius, half_width);
        prims.push(part(
            &format!("{path}Tread"),
            role,
            crate::mesh::mat([0.078, 0.073, 0.064], 0.0, 0.84),
            rest,
            tread,
        ));
    }
    let hub = wheel_hub(
        radius,
        half_width,
        section,
        segments,
        center.x.signum() as f32,
    );
    prims.push(part(&format!("{path}Hub"), role, GEAR_ALUMINIUM, rest, hub));
}

fn wheel_hub(
    radius: f32,
    half_width: f32,
    section: impl Fn(&[[f32; 2]]) -> Vec<[f32; 2]>,
    segments: u32,
    outboard: f32,
) -> MeshBuilder {
    let mut hub = MeshBuilder::new();
    let rim = section(&[
        [-0.87, 0.0],
        [-0.87, 0.12],
        [-0.83, 0.15],
        [-0.74, 0.17],
        [-0.73, 0.37],
        [-0.76, 0.4],
        [-0.88, 0.42],
        [-0.89, 0.44],
        [-0.87, 0.455],
        [-0.82, 0.46],
        [0.82, 0.46],
        [0.87, 0.455],
        [0.89, 0.44],
        [0.88, 0.42],
        [0.76, 0.4],
        [0.73, 0.37],
        [0.74, 0.17],
        [0.83, 0.15],
        [0.87, 0.12],
        [0.87, 0.0],
    ]);
    hub.revolve(Vec3::ZERO, Vec3::X, &rim, segments);
    for side in [-1.0, 1.0] {
        let axis = Vec3::X * side;
        if side == outboard {
            hub.revolve(
                Vec3::ZERO,
                axis,
                &section(&[
                    [0.77, 0.400],
                    [0.837, 0.415],
                    [0.882, 0.415],
                    [0.894, 0.402],
                    [0.884, 0.395],
                    [0.904, 0.382],
                    [0.932, 0.22],
                    [0.942, 0.0],
                ]),
                segments,
            );
            continue;
        }
        let centre = axis * (half_width * 0.87);
        hub.tube(
            centre,
            centre + axis * 0.009,
            radius * 0.095,
            radius * 0.078,
            24,
        );
        for step in 0..8 {
            let a = std::f32::consts::TAU * step as f32 / 8.0;
            let bolt =
                axis * (half_width * 0.735) + Vec3::new(0.0, a.sin(), a.cos()) * (radius * 0.205);
            hub.tube(bolt, bolt + axis * 0.004, 0.012, 0.012, 14);
            hub.tube(bolt + axis * 0.004, bolt + axis * 0.013, 0.008, 0.008, 6);
        }
    }
    hub
}

/// USMC 127-GR-8-72001 shows a diamond tread on the nose wheel of 43-2239.
/// Pitch and wear are estimates. Staggered rows follow the shoulder curvature.
fn diamond_tread(radius: f32, half_width: f32) -> MeshBuilder {
    const COUNT: i32 = 36;
    let pitch = std::f32::consts::TAU / COUNT as f32;
    let mut mesh = MeshBuilder::new();
    for row in -3_i32..=3 {
        for index in 0..COUNT {
            let a = pitch * (index as f32 + 0.5 * row.rem_euclid(2) as f32);
            let point = |dx: f32, da: f32, depth: f32| {
                let u = (row as f32 + dx) * 0.177;
                let theta = a + da * 0.5 * pitch;
                let r = radius * (1.0 - 0.055 * u.powi(2) - 0.10 * u.powi(4)) - depth;
                Vec3::new(u * half_width, r * theta.sin(), r * theta.cos())
            };
            let corners = |s: f32, d: f32| {
                [
                    point(-s, 0.0, d),
                    point(0.0, s, d),
                    point(s, 0.0, d),
                    point(0.0, -s, d),
                ]
            };
            let centre = point(0.0, 0.0, 0.0);
            let outward = Vec3::new(0.0, a.sin(), a.cos());
            let top = corners(0.86, 0.0005);
            let bottom = corners(0.98, 0.008);
            for ((p, q), (b, c)) in top
                .iter()
                .zip(top.iter().cycle().skip(1))
                .zip(bottom.iter().zip(bottom.iter().cycle().skip(1)))
            {
                mesh.polygon(&[centre, *p, *q], outward);
                mesh.polygon(&[*p, *b, *c, *q], (*p + *q) * 0.5 - centre);
            }
        }
    }
    mesh
}

/// The dark circumferential bands and plain outboard hub cover are visible on
/// opposite wheels in USMC 127-GR-8-72001. Groove widths and depths are estimates.
fn main_tread(section: &mut Vec<[f32; 2]>, width: f32, radius: f32) {
    for side in [-1.0, 1.0] {
        for (x, r) in [
            (0.181, 0.998),
            (0.203, 0.9975),
            (0.220, 0.982),
            (0.248, 0.982),
            (0.263, 0.9965),
            (0.375, 0.991),
            (0.393, 0.990),
            (0.406, 0.976),
            (0.436, 0.975),
            (0.448, 0.987),
            (0.468, 0.985),
        ] {
            // Only the tread runs monotonically across the axle. The
            // sidewalls double back on themselves from each shoulder to the bead.
            let at = side * x * width;
            let index = section
                .iter()
                .position(|p| p[0] > at)
                .unwrap_or(section.len());
            section.insert(index, [at, r * radius]);
        }
    }
}

const TYRE_SECTION: &[[f32; 2]] = &[
    [-0.82, 0.46],
    [-0.88, 0.49],
    [-0.938, 0.543],
    [-0.951, 0.546],
    [-0.947, 0.553],
    [-0.96, 0.57],
    [-1.0, 0.68],
    [-0.98, 0.78],
    [-0.89, 0.87],
    [-0.74, 0.94],
    [-0.53, 0.98],
    [-0.28, 0.996],
    [0.0, 1.0],
    [0.28, 0.996],
    [0.53, 0.98],
    [0.74, 0.94],
    [0.89, 0.87],
    [0.98, 0.78],
    [1.0, 0.68],
    [0.96, 0.57],
    [0.947, 0.553],
    [0.951, 0.546],
    [0.938, 0.543],
    [0.88, 0.49],
    [0.82, 0.46],
];
