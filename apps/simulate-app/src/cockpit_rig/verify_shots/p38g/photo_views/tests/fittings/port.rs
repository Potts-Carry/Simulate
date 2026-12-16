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
