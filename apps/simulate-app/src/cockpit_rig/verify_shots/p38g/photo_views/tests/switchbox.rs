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
