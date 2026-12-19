//! Sample the moving door triangles across full gear travel (`0..=100`):
//! - `0..16` (`DOOR_LEAD = 0.16`): against the stowed wheel's conservative
//!   revolved convex-hull profile (valid for every wheel rotation phase).
//! - `16..=100`: against the bounding tire cylinder as the leg swings through
//!   the open doors.
use glam::{DMat4, DQuat, DVec2, DVec3, Vec3};

use super::triangles;
use crate::{P38GearPose, P38MeshPrim, p38g_mesh_prims};

/// Collect the wheel + tread vertices and return `(half_width, max_radius, upper_hull)`.
fn tire_bounds(prims: &[P38MeshPrim], wheel_path: &str) -> (f64, f64, Vec<[f64; 2]>) {
    let tread = format!("{wheel_path}Tread");
    let mut pts: Vec<[f64; 2]> = prims
        .iter()
        .filter(|part| part.prim_path == wheel_path || part.prim_path == tread)
        .flat_map(|part| &part.vertices)
        .map(|v| {
            let p = Vec3::from_array(v.position).as_dvec3();
            [p.x, p.y.hypot(p.z)]
        })
        .collect();
    let (width, radius) = pts.iter().fold((0.0_f64, 0.0_f64), |(w, r), &[x, rad]| {
        (w.max(x.abs()), r.max(rad))
    });
    pts.sort_by(|a, b| a[0].total_cmp(&b[0]).then_with(|| b[1].total_cmp(&a[1])));
    let mut dedup: Vec<[f64; 2]> = Vec::new();
    for pt in pts {
        if dedup
            .last()
            .is_some_and(|prev| (pt[0] - prev[0]).abs() < 1e-9)
        {
            continue;
        }
        dedup.push(pt);
    }
    let mut hull: Vec<[f64; 2]> = Vec::new();
    for pt in dedup {
        while hull.len() >= 2 {
            let Some(&a) = hull.get(hull.len() - 2) else {
                break;
            };
            let Some(&b) = hull.last() else { break };
            let cross = (b[0] - a[0]) * (pt[1] - a[1]) - (b[1] - a[1]) * (pt[0] - a[0]);
            if cross >= 0.0 {
                hull.pop();
            } else {
                break;
            }
        }
        hull.push(pt);
    }
    (width, radius, hull)
}

#[test]
fn tires_clear_the_door_shells_across_full_gear_travel() {
    let prims = p38g_mesh_prims();
    for (wheel, bay) in [
        ("NoseWheel", "NoseBay"),
        ("WheelLeft", "MainBayLeft"),
        ("WheelRight", "MainBayRight"),
    ] {
        let wheel_path = format!("/P38g/Gear/{wheel}");
        let wheel = prims
            .iter()
            .find(|p| p.prim_path == wheel_path)
            .expect("wheel prim");
        let (width, radius, profile) = tire_bounds(&prims, &wheel_path);
        for door in prims
            .iter()
            .filter(|p| p.prim_path.contains(&format!("/{bay}/GearDoor")))
        {
            let hinge = door.custom_hinge_axis.expect("door hinge");
            let local = door.rest_to_aircraft.inverse();
            let tris = triangles(door);
            for step in 0..=100 {
                let extension = f64::from(step) / 100.0;
                let pose = P38GearPose {
                    extension,
                    compression_m: [0.0; 3],
                    phase_rad: [0.0; 3],
                    steer_rad: 0.0,
                };
                let inv_wheel = (wheel.rest_to_aircraft
                    * pose.delta(&wheel.prim_path).expect("joint"))
                .inverse();
                let rotation = DMat4::from_quat(DQuat::from_scaled_axis(
                    hinge * P38GearPose::door_fraction(extension),
                ));
                let door_to_wheel = inv_wheel * door.rest_to_aircraft * rotation * local;
                for triangle in &tris {
                    let corners = triangle.map(|p| door_to_wheel.transform_point3(p.as_dvec3()));
                    if step < 16 {
                        let gap = profile_clearance(corners, &profile);
                        assert!(
                            gap > 0.0,
                            "{} at {extension:.2}: stowed tire profile overlaps door by {:.2} mm",
                            door.prim_path,
                            -gap * 1000.0
                        );
                    } else {
                        let distance = slab_radius(corners, width);
                        assert!(
                            distance > radius,
                            "{} at {extension:.2}: tire bound overlaps door by {:.2} mm",
                            door.prim_path,
                            (radius - distance) * 1000.0
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn profile_clearance_rejects_an_intruding_triangle() {
    let profile = [[-0.2, 0.25], [-0.1, 0.34], [0.1, 0.34], [0.2, 0.25]];
    let outside = [
        DVec3::new(-0.15, 0.0, 0.36),
        DVec3::new(0.15, 0.0, 0.36),
        DVec3::new(0.0, 0.08, 0.36),
    ];
    assert!(profile_clearance(outside, &profile) > 0.015);
    let intruding = [
        DVec3::new(-0.15, 0.0, 0.30),
        DVec3::new(0.15, 0.0, 0.30),
        DVec3::new(0.0, 0.08, 0.30),
    ];
    assert!(profile_clearance(intruding, &profile) < -0.03);
}

fn clip_x(poly: &[DVec3], bound: f64, sign: f64) -> Vec<DVec3> {
    let mut clipped = Vec::new();
    for (&a, &b) in poly.iter().zip(poly.iter().cycle().skip(1)) {
        let a_in = sign * (a.x - bound) <= 0.0;
        let b_in = sign * (b.x - bound) <= 0.0;
        if a_in {
            clipped.push(a);
        }
        if a_in != b_in {
            clipped.push(a.lerp(b, (bound - a.x) / (b.x - a.x)));
        }
    }
    clipped
}

fn edge_frustum_clearance(a: DVec3, b: DVec3, x0: f64, r0: f64, slope: f64) -> f64 {
    let gap_at = |p: DVec3| p.y.hypot(p.z) - (r0 + slope * (p.x - x0));
    let mut best = gap_at(a).min(gap_at(b));
    let q0 = DVec2::new(a.y, a.z);
    let dq = DVec2::new(b.y - a.y, b.z - a.z);
    let dq_len = dq.length();
    if dq_len > 1e-12 {
        let t_perp = -q0.dot(dq) / (dq_len * dq_len);
        let h = (q0 + dq * t_perp).length();
        let k = slope * (b.x - a.x) / dq_len;
        if k.abs() < 1.0 - 1e-12 {
            let t_star = (t_perp + h * k / (dq_len * (1.0 - k * k).sqrt())).clamp(0.0, 1.0);
            best = best.min(gap_at(a.lerp(b, t_star)));
        }
        if h < 1e-12 && (0.0..=1.0).contains(&t_perp) {
            best = best.min(gap_at(a.lerp(b, t_perp)));
        }
    }
    best
}

fn profile_clearance(corners: [DVec3; 3], profile: &[[f64; 2]]) -> f64 {
    let (Some(first), Some(last)) = (profile.first(), profile.last()) else {
        return f64::INFINITY;
    };
    if corners.iter().all(|p| p.x > last[0]) || corners.iter().all(|p| p.x < first[0]) {
        return f64::INFINITY;
    }
    let mut best = f64::INFINITY;
    for seg in profile.windows(2) {
        let [p0, p1] = seg else { continue };
        let ([x0, r0], [x1, r1]) = (*p0, *p1);
        if corners.iter().all(|p| p.x > x1) || corners.iter().all(|p| p.x < x0) {
            continue;
        }
        let poly = clip_x(&clip_x(&corners, x1, 1.0), x0, -1.0);
        if poly.len() < 3 {
            continue;
        }
        let (mut pos, mut neg) = (false, false);
        let slope = (r1 - r0) / (x1 - x0);
        for (&a, &b) in poly.iter().zip(poly.iter().cycle().skip(1)) {
            let side = a.with_x(0.0).cross(b.with_x(0.0)).x;
            pos |= side > 1e-12;
            neg |= side < -1e-12;
            best = best.min(edge_frustum_clearance(a, b, x0, r0, slope));
        }
        if pos != neg {
            return -r0.max(r1);
        }
    }
    best
}

fn slab_radius(corners: [DVec3; 3], width: f64) -> f64 {
    // Clip to the tire's axial width, then take the closest point to the
    // axle in the resulting polygon's 2-D projection.
    if corners.iter().all(|p| p.x > width) || corners.iter().all(|p| p.x < -width) {
        return f64::INFINITY;
    }
    let poly = clip_x(&clip_x(&corners, width, 1.0), -width, -1.0);
    let (mut pos, mut neg) = (false, false);
    let mut closest = f64::INFINITY;
    for (&a, &b) in poly.iter().zip(poly.iter().cycle().skip(1)) {
        let (a, b) = (a.with_x(0.0), b.with_x(0.0));
        let side = a.cross(b).x;
        pos |= side > 1e-12;
        neg |= side < -1e-12;
        let edge = b - a;
        let t = (-a.dot(edge) / edge.length_squared().max(1e-20)).clamp(0.0, 1.0);
        closest = closest.min((a + edge * t).length());
    }
    if pos != neg { 0.0 } else { closest }
}
