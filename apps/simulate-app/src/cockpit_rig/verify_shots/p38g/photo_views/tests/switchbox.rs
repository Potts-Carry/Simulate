//! The diameter alone does not constrain the rake of the switch box.
//! Use the bright outer edges on the same three exposures as the panel
//! screws. These marks constrain the sheet, not the camera resection.

use super::super::Z4986_CAMERA;
use super::{AirframeCamera, DVec2, DVec3, project, wing_cameras};

fn check_contour(
    rim: &[DVec3],
    camera: &AirframeCamera,
    size: [u32; 2],
    samples: &[[f64; 2]],
    rms_limit: f64,
) {
    // The projected ring is convex. Sample its supporting lines so
    // the unobserved half and the inside lip cannot stand in for the rim.
    let pixels: Vec<_> = rim.iter().map(|&p| project(camera, size, p)).collect();
    let mut gaps = vec![f64::NEG_INFINITY; samples.len()];
    for d in 0..360 {
        let dir = DVec2::from_angle(f64::from(d).to_radians());
        let edge = pixels
            .iter()
            .map(|p| p.dot(dir))
            .fold(f64::NEG_INFINITY, f64::max);
        for (&xy, gap) in samples.iter().zip(&mut gaps) {
            *gap = gap.max(DVec2::from(xy).dot(dir) - edge);
        }
    }
    let rms = (gaps.iter().map(|v| v * v).sum::<f64>() / samples.len() as f64).sqrt();
    assert!(
        rms < rms_limit && gaps.iter().all(|v| v.abs() < 2.6),
        "rms {rms}, {gaps:?}"
    );
}

#[test]
fn one_folded_lid_registers_the_ignition_rim_and_both_meter_rims() {
    let parts = sim_p38g::p38g_mesh_prims();
    let part = parts
        .iter()
        .find(|p| p.prim_path.ends_with("/SwitchBoxes/Rims"))
        .unwrap();
    let mut rings: [Vec<DVec3>; 3] = Default::default();
    for p in &part.vertices {
        let v = part
            .rest_to_aircraft
            .transform_point3(DVec3::from(p.position.map(f64::from)));
        let i = if v.x < 0. {
            0
        } else if v.x < 0.3 {
            1
        } else {
            2
        };
        rings[i].push(v);
    }
    let [ignition, volts, amps] = rings;
    for ((_, size, camera), (marks, limit)) in wing_cameras()
        .into_iter()
        .zip([(LEFT, 1.27), (RIGHT, 0.94)])
    {
        check_contour(&ignition, &camera, size, marks, limit);
    }
    for (vertices, observations, limit) in [
        (&ignition, FRONT, 0.66),
        (&volts, VOLTS, 0.76),
        (&amps, AMPS, 0.91),
    ] {
        check_contour(vertices, &Z4986_CAMERA, [788, 619], observations, limit);
    }
}

const LEFT: &[[f64; 2]] = &[
    [90.0, 358.2],
    [94.0, 358.2],
    [98.4, 358.8],
    [103.0, 360.2],
    [106.0, 361.6],
    [109.5, 363.7],
    [113.0, 367.6],
    [111.5, 381.5],
    [106.0, 385.5],
    [100.2, 387.3],
    [95.0, 388.3],
    [90.0, 388.7],
    [85.0, 388.3],
    [81.0, 387.6],
    [75.0, 385.2],
    [71.6, 383.2],
];

const RIGHT: &[[f64; 2]] = &[
    [383.0, 422.7],
    [387.5, 425.3],
    [392.0, 427.3],
    [398.5, 428.5],
    [404.0, 428.5],
    [410.0, 427.8],
    [416.0, 425.9],
    [421.0, 423.2],
];

const FRONT: &[[f64; 2]] = &[
    [343.5, 374.5],
    [344.7, 368.0],
    [348.4, 363.2],
    [352.5, 360.0],
    [356.7, 357.8],
    [362.0, 356.3],
    [368.0, 355.4],
    [373.0, 355.6],
    [378.9, 356.5],
    [384.0, 359.1],
    [387.2, 361.4],
    [390.7, 365.5],
    [391.9, 369.8],
    [392.3, 373.5],
    [391.4, 379.0],
    [389.2, 382.9],
    [385.0, 386.9],
    [377.7, 390.4],
    [372.0, 391.8],
    [366.1, 391.9],
    [360.0, 391.1],
    [356.0, 390.1],
    [348.0, 384.5],
    [345.0, 380.7],
];

const VOLTS: &[[f64; 2]] = &[
    [559.4, 359.8],
    [560.8, 354.9],
    [564.6, 351.2],
    [571.0, 348.3],
    [579.0, 347.5],
    [587.0, 348.5],
    [594.5, 351.7],
    [599.7, 356.4],
    [601.0, 362.0],
    [599.0, 367.0],
    [593.0, 372.4],
    [586.0, 375.5],
    [579.0, 375.6],
    [573.0, 374.5],
    [568.0, 372.2],
    [562.0, 367.7],
];

const AMPS: &[[f64; 2]] = &[
    [606.5, 358.4],
    [607.3, 354.5],
    [611.3, 350.4],
    [617.6, 346.8],
    [627.0, 345.6],
    [634.5, 347.5],
    [640.5, 351.0],
    [644.7, 355.1],
    [641.4, 368.3],
    [635.0, 372.4],
    [627.0, 373.7],
    [620.4, 373.1],
    [614.0, 370.7],
    [609.0, 366.9],
];

fn cap(parts: &[sim_p38g::P38MeshPrim], key: &str, x: f64, bat: bool) -> DVec3 {
    let metal = parts.iter().find(|p| p.prim_path.ends_with(key)).unwrap();
    let travel = if bat {
        DVec3::new(0., 1., 1.)
    } else {
        DVec3::new(0., -0.0895, 1.)
    };
    let within = metal
        .vertices
        .iter()
        .map(|v| {
            metal
                .rest_to_aircraft
                .transform_point3(DVec3::from(v.position.map(f64::from)))
        })
        .filter(|p| (p.x - x).abs() < 0.0042 && p.y > 0.745 && p.z > 0.150);
    let last = within
        .clone()
        .map(|p| p.dot(travel))
        .fold(f64::NEG_INFINITY, f64::max);
    let depth = if bat { 0.004 } else { 0.0013 };
    let (sum, count) = within
        .filter(|p| p.dot(travel) > last - depth)
        .fold((DVec3::ZERO, 0_usize), |(s, n), p| (s + p, n + 1));
    assert!(count > 8, "missing {key} {x}");
    sum / count as f64
}

#[test]
fn the_end_of_each_bat_and_each_pale_button_registers_above_the_nut() {
    let parts = sim_p38g::p38g_mesh_prims();
    let [(name, size, port), _] = wing_cameras();
    let forward = |p| project(&Z4986_CAMERA, [788, 619], p);
    for (x, uv, xy) in [
        (0.027, [434.7, 367.6], [151.9, 352.4]),
        (0.047, [446.8, 368.2], [162.4, 349.0]),
        (0.109, [485.6, 356.6], [188.2, 332.6]),
    ] {
        let p = cap(&parts, "/SwitchBoxes/Graduations", x, false);
        let wing = project(&port, size, p);
        assert!(
            forward(p).distance(DVec2::from(uv)) < 1.4,
            "Z-4986 {} {p}",
            forward(p)
        );
        assert!(wing.distance(DVec2::from(xy)) < 2.4, "{name} {wing}");
    }
    for (x, uv, side) in [
        (0.069, [460.4, 351.5], Some([165.7, 334.9])),
        (0.089, [472., 351.4], Some([175.5, 333.])),
        (0.129, [497.7, 350.8], None),
        (0.149, [509.5, 351.0], None),
        (0.169, [521.6, 350.7], None),
        (0.189, [533.7, 350.3], None),
    ] {
        let p = cap(&parts, "/SwitchBoxes/Toggles", x, true);
        assert!(
            forward(p).distance(DVec2::from(uv)) < 1.8,
            "Z-4986 {} {p}",
            forward(p)
        );
        if let Some(q) = side {
            let wing = project(&port, size, p);
            assert!(wing.distance(DVec2::from(q)) < 1.9, "{name} {wing}");
        }
    }
}

#[test]
fn the_lower_cover_matches_the_four_edges_in_each_wing_image() {
    let parts = sim_p38g::p38g_mesh_prims();
    let part = parts
        .iter()
        .find(|p| p.prim_path.ends_with("/SwitchBoxes/Plated"))
        .unwrap();
    let rim: Vec<_> = part
        .vertices
        .iter()
        .map(|v| {
            part.rest_to_aircraft
                .transform_point3(DVec3::from(v.position.map(f64::from)))
        })
        .filter(|v| v.z < 0.065 && (0.036..0.126).contains(&v.x) && v.y < 0.661)
        .collect();
    let [(_, ls, l), (_, rs, r)] = wing_cameras();
    check_contour(
        &rim,
        &l,
        ls,
        &[
            [192.2, 425.1],
            [204.3, 421.3],
            [211.5, 419.1],
            [223.5, 415.1],
            [228.2, 417.4],
            [228.9, 425.5],
            [228.9, 430.3],
            [229.8, 438.4],
            [225.3, 442.9],
            [213.3, 446.2],
            [206.3, 448.9],
            [194.3, 452.1],
            [189.8, 451.2],
            [189.2, 443.],
            [188.8, 438.1],
            [188.1, 429.9],
        ],
        0.98,
    );
    check_contour(
        &rim,
        &r,
        rs,
        &[
            [448.4, 511.9],
            [461.5, 516.3],
            [469.2, 519.2],
            [482.5, 522.9],
            [487.1, 528.4],
            [486.9, 537.7],
            [486.2, 543.3],
            [485.8, 552.5],
            [480.8, 554.8],
            [468., 549.9],
            [462.9, 548.1],
            [450.1, 543.2],
            [443.2, 535.1],
            [443.2, 531.5],
            [443.2, 526.9],
            [444.2, 518.8],
        ],
        0.98,
    );
}
