//! Sample the simulator atlas through the printed metalwork. Plate
//! axes and measured offsets are independent of the UV generator.

use super::{PartSurface, UsdAircraftAsset, Vec3, p38};

fn white(asset: &UsdAircraftAsset, suffix: &str, spots: &[[f32; 4]]) {
    let up = Vec3::new(0., 1., 0.0895).normalize();
    ink(asset, suffix, Vec3::X, up, 145, spots);
}

fn ink(
    asset: &UsdAircraftAsset,
    suffix: &str,
    right: Vec3,
    up: Vec3,
    threshold: u8,
    spots: &[[f32; 4]],
) {
    let part = asset
        .parts()
        .iter()
        .find(|p| p.prim_path.ends_with(suffix))
        .unwrap();
    let PartSurface::Display {
        uv_rect: [u, v, du, dv],
        glow_rgb,
    } = part.surface
    else {
        panic!("missing artwork on {suffix}")
    };
    assert_eq!(glow_rgb, [0.; 3]);
    let atlas = asset.display_atlas().unwrap();
    let (width, height) = atlas.size();
    let rgba = atlas.levels().first().unwrap();
    let low = (u * width as f32).round() as usize;
    let top = (v * height as f32).round() as usize;
    let side = (du * width as f32).round() as usize;
    assert_eq!(side, (dv * height as f32).round() as usize);
    let origin = part.vertices.first().unwrap();
    for p in &part.vertices {
        assert!(
            p.uv.iter().all(|v| (0.015..=0.985).contains(v)),
            "{suffix} samples the atlas edge"
        );
        let d = Vec3::from(p.position) - Vec3::from(origin.position);
        let [dx, dy] = [d.dot(right), -d.dot(up)];
        let [a, b] = [p.uv[0] - origin.uv[0], p.uv[1] - origin.uv[1]];
        assert!((dx * b - dy * a).abs() < 1e-6 && dx * a + dy * b >= -1e-8);
    }
    for &[cx, cy, w, h] in spots {
        let coord = |z: f32| ((z * (31. / 32.) + 1.) * side as f32 * 0.5).round() as usize;
        let mut count = 0usize;
        for row in coord(cy - h)..coord(cy + h) {
            for col in coord(cx - w)..coord(cx + w) {
                let i = 4 * ((top + row) * width as usize + low + col);
                assert_eq!(rgba[i + 3], 0);
                count = count.wrapping_add(usize::from(rgba[i] > threshold));
            }
        }
        assert!(count > 35, "{suffix} ({cx},{cy}) has {count} ink pixels");
    }
}

#[test]
fn the_shared_stop_and_both_engine_legends_print_on_the_lacquer() {
    let asset = p38();
    white(
        &asset,
        "/ignition_b5/print",
        &[
            [-0.552, -0.09, 0.1, 0.04],
            [0.552, -0.09, 0.1, 0.04],
            [0., 0.215, 0.15, 0.04],
            [0., 0.73, 0.12, 0.04],
        ],
    );
}

#[test]
fn both_electrical_fans_have_their_own_legends_and_eccentric_scales() {
    let asset = p38();
    white(
        &asset,
        "/dc_volts/print",
        &[[0., -0.628, 0.26, 0.068], [0., -0.39, 0.1, 0.056]],
    );
    white(
        &asset,
        "/dc_amps/print",
        &[[0., -0.812, 0.24, 0.064], [0., -0.47, 0.1, 0.06]],
    );
}

#[test]
fn the_contact_plates_have_both_engine_names_and_the_later_split_starter() {
    let asset = p38();
    white(
        &asset,
        "/oil_dilution/print",
        &[[-0.34, 0.65, 0.16, 0.065], [0.34, 0.65, 0.16, 0.065]],
    );
    white(
        &asset,
        "/light_switches/print",
        &[
            [-0.87, 0.274, 0.087, 0.035],
            [-0.58, 0.274, 0.09, 0.035],
            [0.72, -0.316, 0.22, 0.041],
        ],
    );
}

#[test]
fn the_oxygen_drawings_register_on_both_split_masks_and_the_demand_cover() {
    let asset = p38();
    ink(
        &asset,
        "/flow_a1/print",
        Vec3::X,
        Vec3::new(0., 0.463296, 0.886204),
        145,
        &[
            [0., -0.889, 0.24, 0.037],
            [0., -0.774, 0.19, 0.047],
            [0., 0.751, 0.44, 0.043],
            [0., 0.88, 0.26, 0.036],
        ],
    );
    let q = glam::Quat::from_euler(
        glam::EulerRot::YXZ,
        2.1_f32.to_radians(),
        11.2_f32.to_radians(),
        -157_f32.to_radians(),
    );
    let right = q * Vec3::X;
    let up = q * Vec3::Y;
    ink(
        &asset,
        "/oxygen_regulator/print",
        right,
        up,
        69,
        &[
            [0.754, 0., 0.042, 0.20],
            [0.604, 0.0, 0.040, 0.15],
            [-0.24, -0.595, 0.10, 0.06],
        ],
    );
    ink(
        &asset,
        "/oxygen_regulator/print",
        right,
        up,
        160,
        &[[-0.578, 0.496, 0.071, 0.073], [-0.352, 0.671, 0.071, 0.073]],
    );
}

#[test]
fn the_primer_print_wraps_the_convex_grip_and_marks_the_fixed_ring() {
    let asset = p38();
    let up = Vec3::new(0., 0.9822872, 0.1873813);
    ink(
        &asset,
        "/primer_handle/print",
        Vec3::X,
        up,
        145,
        &[
            [0., -0.33, 0.28, 0.044],
            [0., 0.32, 0.28, 0.044],
            [0., -0.49, 0.07, 0.033],
            [-0.46, 0., 0.027, 0.09],
            [0.46, 0., 0.027, 0.09],
        ],
    );
    ink(
        &asset,
        "/primer_index/print",
        Vec3::X,
        up,
        185,
        &[
            [-0.70, 0.52, 0.10, 0.10],
            [0.7, 0.52, 0.10, 0.10],
            [0., -0.87, 0.12, 0.045],
        ],
    );
}

#[test]
fn the_rudder_plate_holds_its_heading_and_index_above_the_slot() {
    let asset = p38();
    ink(
        &asset,
        "/rudder_trim/print",
        Vec3::X,
        Vec3::new(0., 0.9822872, 0.1873813),
        145,
        &[
            [0., -0.73, 0.21, 0.061],
            [-0.205, -0.543, 0.11, 0.05],
            [0.223, -0.543, 0.13, 0.05],
            [0., -0.535, 0.019, 0.051],
        ],
    );
}

#[test]
fn painted_legends_keep_the_finish_of_their_support() {
    let asset = p38();
    let finish = |path: &str| {
        let path = format!("/P38g/CockpitInterior/{path}");
        asset
            .parts()
            .iter()
            .find(|p| p.prim_path == path)
            .unwrap()
            .material
    };
    for (host, legends) in [
        ("PortLiner/Fold", &["PortWalkLimit"][..]),
        ("LightingCases", &["PortLights"]),
        (
            "FuelSelectors/Plates",
            &[
                "LeftMain",
                "RightTankSelector",
                "RightTankRear",
                "LeftTankOff",
            ],
        ),
        ("PortLiner/Skin", &["PortColdAir"]),
        (
            "InstrumentPanel/Mounts",
            &["PanelSuction", "PanelPumpL", "PanelPumpR", "PanelNormal"],
        ),
        ("InstrumentPanel/Binding", &["FrontFuel", "RearFuel"]),
        ("InstrumentPanel/Compass/Bracket", &["PanelCompassType"]),
        (
            "InstrumentPanel/Compass/Case",
            &["PanelCompassNS", "PanelCompassEW"],
        ),
    ] {
        for legend in legends {
            assert_eq!(
                finish(&format!("Placards/{legend}")),
                finish(host),
                "{legend}"
            );
        }
    }
}
