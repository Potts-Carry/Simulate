//! The port lamp is in the foreground of the right wing exposure.
//! T.O. 01-75FB-1 fig. 9 also sees its roof and end plate. Measure the
//! shared surfaces before checking equipment hidden in the wing view.

use super::super::super::camera::LEFT_REAR;
use super::{DVec2, DVec3, midpoint, p38g_mesh_prims, project, wing_cameras};

fn figure_nine(p: DVec3, mark: [f64; 2], limit: f64) {
    let q = project(&LEFT_REAR, [380, 198], p);
    assert!(
        q.distance(DVec2::from(mark)) <= limit,
        "fig. 9 {p} projects to {q}, measured {mark:?}"
    );
}

#[test]
fn the_port_dimmer_and_fastenings_align_in_both_views() {
    let parts = p38g_mesh_prims();
    let cap = midpoint(&parts, "/SwitchCaps", |p| p.x > -0.288);
    figure_nine(cap, [345., 106.5], 1.35);
    let (_, size, camera) = wing_cameras()
        .into_iter()
        .find(|(name, _, _)| *name == "right")
        .unwrap();
    let q = project(&camera, size, cap);
    assert!(
        q.distance(DVec2::new(75.3, 498.9)) <= 1.05,
        "right wing {q}"
    );
    for (fore, uv) in [(false, [323.4, 30.35]), (true, [352.2, 33.])] {
        let screw = midpoint(&parts, "/PortLamp/Trim", |p| {
            p.z > 0.272 && (p.y > 0.18) == fore
        });
        figure_nine(screw, uv, 1.55);
    }
    for (above, inboard, uv) in [
        (true, false, [294., 22.7]),
        (true, true, [296., 66.]),
        (false, false, [256.2, 44.]),
        (false, true, [258.45, 81.9]),
    ] {
        let screw = midpoint(&parts, "/PortLamp/Trim", |p| {
            p.x < -0.324
                && p.y < 0.143
                && p.z > 0.147
                && (p.z > 0.2) == above
                && (p.x > -0.357) == inboard
        });
        figure_nine(screw, uv, 1.1);
    }
}

// Points on the unobscured dark/light transitions, in scan coordinates.
// Neither disc participates in the solution for LEFT_REAR.
const RIMS: [[[f64; 2]; 11]; 2] = [
    [
        [199.7, 138.9],
        [199.3, 145.2],
        [188.5, 161.1],
        [162.8, 157.4],
        [158.9, 152.2],
        [156.1, 146.6],
        [155.1, 132.4],
        [157., 126.2],
        [160.5, 120.3],
        [167.1, 116.1],
        [193.1, 121.9],
    ],
    [
        [263., 141.9],
        [262.2, 148.1],
        [254.4, 159.9],
        [238.6, 161.2],
        [232.5, 158.9],
        [223.3, 148.1],
        [225., 124.1],
        [229.5, 119.9],
        [237.1, 116.1],
        [243.4, 116.],
        [259.1, 126.4],
    ],
];

#[test]
fn both_tank_rims_and_the_raised_heads_follow_the_port_shelf() {
    let parts = p38g_mesh_prims();
    let name = "/FuelSelectors/Plates";
    let plate = parts.iter().find(|p| p.prim_path.ends_with(name)).unwrap();
    for (marks, (fore, head)) in RIMS
        .into_iter()
        .zip([(false, [187.5, 135.5]), (true, [253.7, 135.3])])
    {
        let on_face = |p: DVec3| p.z > -0.1155 && p.y > 0.05 && (p.y > 0.16) == fore;
        let centre = midpoint(&parts, name, on_face);
        let mut rim = plate
            .vertices
            .iter()
            .map(|v| {
                plate
                    .rest_to_aircraft
                    .transform_point3(DVec3::from(v.position.map(f64::from)))
            })
            .filter(|&v| on_face(v) && v.distance(centre) > 0.041)
            .map(|p| project(&LEFT_REAR, [380, 198], p))
            .collect::<Vec<_>>();
        let axis = project(&LEFT_REAR, [380, 198], centre);
        rim.sort_unstable_by(|a, b| (*a - axis).to_angle().total_cmp(&(*b - axis).to_angle()));
        rim.dedup_by(|a, b| a.distance(*b) < 1e-6);
        rim.push(*rim.first().unwrap());
        let mut squares = 0.;
        for mark in marks {
            let d = rim
                .array_windows::<2>()
                .map(|&[a, b]| {
                    let p = DVec2::from(mark);
                    let edge = b - a;
                    let k = (p - a).dot(edge) / edge.length_squared();
                    p.distance(a + k.clamp(0., 1.) * edge)
                })
                .fold(f64::INFINITY, f64::min);
            assert!(d < 2.4, "rim misses {mark:?} by {d} px");
            squares += d * d;
        }
        assert!((squares / marks.len() as f64).sqrt() < 1.3);
        let cap = midpoint(&parts, "/FuelSelectors/Fasteners", |p| {
            p.z > -0.082 && p.x > -0.315 && p.y > 0.065 && (p.y > 0.16) == fore
        });
        figure_nine(cap, head, 1.9);
    }
}

#[test]
fn the_lamp_conduit_follows_both_edges_past_the_clamp() {
    use super::sections::{across, edges};
    let (_, size, cam) = wing_cameras()
        .into_iter()
        .find(|(n, _, _)| *n == "right")
        .unwrap();
    let parts = p38g_mesh_prims();
    let part = parts
        .iter()
        .find(|p| p.prim_path.ends_with("/PortLamp/Lead"))
        .unwrap();
    let lines = edges(part, |p| project(&cam, size, p));
    let marks = [
        [54.5, 578.],
        [52.8, 582.],
        [49.1, 588.],
        [46., 593.],
        [42., 600.],
        [40., 605.],
        [37.8, 610.],
        [35.7, 617.],
        [34.8, 623.],
        [34.4, 633.],
        [34., 640.],
        [33.6, 645.],
    ];
    for [x, y] in marks {
        let (mid, w) = across(&lines, DVec2::new(x, y), DVec2::Y);
        assert!(
            mid.abs() < 1. && (9.6..15.0).contains(&w),
            "lead at {y}: centre delta {mid}, span {w}"
        );
    }
}

#[test]
fn the_port_crank_reaches_the_end_of_the_handle_in_figure_nine() {
    let parts = p38g_mesh_prims();
    let web = parts
        .iter()
        .find(|p| p.prim_path.ends_with("/WindowLeft/Arm"))
        .unwrap();
    let axis = f64::from(web.control_joints[0].origin_m[0]);
    let hub = midpoint(&parts, "/WindowLeft/Arm", |p| p.x < -0.390);
    let pin = midpoint(&parts, "/WindowLeft/Grip", |p| p.x < -0.3545);
    let end = midpoint(&parts, "/WindowLeft/Grip", |p| p.x > -0.3301);
    // The base of the spindle disappears behind the round cover.
    // Measure the shaft centre at the arm, where it is visible.
    figure_nine(DVec3::new(axis, hub.y, hub.z), [199.8, 39.25], 0.7);
    figure_nine(DVec3::new(axis, pin.y, pin.z), [153., 42.5], 1.3);
    figure_nine(end, [152.5, 71.], 0.8);
}
