//! Read the baked symbols through their surface mapping. The two small
//! OFF words must be directly above the shafts and BOTH on the line
//! between them.

use super::{PartSurface, UsdAircraftAsset, Vec3, p38};

fn white(asset: &UsdAircraftAsset, suffix: &str, spots: &[[f32; 4]]) {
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
    let up = Vec3::new(0., 1., 0.0895).normalize();
    let origin = part.vertices.first().unwrap();
    for p in &part.vertices {
        assert!(
            p.uv.iter().all(|v| (0.015..=0.985).contains(v)),
            "{suffix} samples the atlas edge"
        );
        let d = Vec3::from(p.position) - Vec3::from(origin.position);
        let [dx, dy] = [d.x, -d.dot(up)];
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
                count = count.wrapping_add(usize::from(rgba[i] > 145));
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
