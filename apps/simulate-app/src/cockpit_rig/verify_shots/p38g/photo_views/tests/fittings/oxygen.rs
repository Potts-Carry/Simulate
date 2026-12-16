//! Check the visible spindle and the four screws independently. In
//! this oblique view the dial blank lies behind the painted hand.

use super::{DVec2, DVec3, centre, limits, points, project, wing_cameras};

#[test]
fn oxygen_gauge_bracket_slopes_down_inboard_below_the_white_release() {
    let state = sim_core::AirframeArticulation::default();
    let (_, size, cam) = wing_cameras()
        .into_iter()
        .find(|(n, _, _)| *n == "right")
        .unwrap();
    let dial = limits(&state, "/Oxygen/oxygen_pressure/empty");
    let pos = project(&cam, size, dial);
    assert!(
        pos.distance(DVec2::new(196., 582.)) < 1.4,
        "regulator centre at {pos}"
    );
    let edges = points(&state, "/Oxygen/Mount")
        .into_iter()
        .map(|p| project(&cam, size, p))
        .collect::<Vec<_>>();
    for uv in [[188., 555.], [224., 571.], [202., 616.], [168., 600.]] {
        let d = edges
            .iter()
            .map(|p| p.distance(DVec2::from(uv)))
            .fold(f64::INFINITY, f64::min);
        assert!(d < 3., "bracket corner {uv:?} missed by {d} px");
    }
}

#[test]
fn pressure_case_fasteners_locate_the_square_pattern_in_the_right_wing_image() {
    let (_, size, cam) = wing_cameras()
        .into_iter()
        .find(|(name, _, _)| *name == "right")
        .unwrap();
    let state = sim_core::AirframeArticulation::default();
    let mount = limits(&state, "/Oxygen/oxygen_pressure/empty");
    let steel = points(&state, "/Oxygen/Rim");
    let angle = 54_f64.to_radians();
    let up = DVec3::new(0., angle.sin(), angle.cos());
    let normal = DVec3::X.cross(up);
    for (i, j, pixel) in [
        (-1., 1., [191.75, 563.5]),
        (1., 1., [213.85, 573.2]),
        (1., -1., [201.75, 600.6]),
        (-1., -1., [178.85, 589.8]),
    ] {
        let head = centre(steel.iter().copied().filter(|v| {
            let delta = *v - mount;
            (delta.x * i - 0.0238).abs() < 0.0033
                && (delta.dot(up) * j - 0.0238).abs() < 0.0033
                && delta.dot(normal) > 0.0026
        }));
        let uv = project(&cam, size, head);
        assert!(
            uv.distance(DVec2::from(pixel)) < 1.1,
            "screw {pixel:?} at {uv}"
        );
    }
    let spindle = centre(steel.iter().copied().filter(|v| v.distance(mount) < 0.005));
    let zero = limits(&state, "/Oxygen/Index");
    let point = project(&cam, size, spindle);
    assert!(
        point.distance(DVec2::new(196.8, 582.3)) < 0.8,
        "hub {point}"
    );
    let d = zero - spindle;
    assert!(d.x < -0.009 && d.dot(up).abs() < 0.0002);
}
