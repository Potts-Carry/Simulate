//! Projected centres alone cannot catch a part hidden by its neighbour.
//! Trace through one subassembly at native scan resolution.

use super::{AirframeCamera, DVec2, DVec3};
use sim_core::AirframeArticulation;
use sim_maplibre::{SlotCameraRole, UsdAircraftAsset};

pub(super) struct Assembly(Vec<(String, Vec<[DVec3; 3]>)>);

fn depth(eye: DVec3, ray: DVec3, [a, b, c]: [DVec3; 3]) -> Option<f64> {
    let u = b - a;
    let v = c - a;
    let delta = eye - a;
    let det = ray.dot(u.cross(v));
    if det.abs() < 1e-13 {
        return None;
    }
    let x = ray.dot(delta.cross(v)) / det;
    let y = ray.dot(u.cross(delta)) / det;
    let t = -delta.dot(u.cross(v)) / det;
    (x >= 0. && y >= 0. && x + y <= 1. && t > 0.).then_some(t)
}

impl Assembly {
    pub(super) fn collect(state: &AirframeArticulation, group: &str) -> Self {
        let asset = UsdAircraftAsset::p38g_shared().unwrap();
        let prefix = format!("/P38g/CockpitInterior/{group}");
        let draws = asset.evaluate_draws(state, SlotCameraRole::PilotEye);
        let mut geometry = Vec::new();
        for draw in draws {
            let part = &asset.parts()[draw.part_index];
            let Some(name) = part.prim_path.strip_prefix(&prefix) else {
                continue;
            };
            let vertices: Vec<_> = part
                .vertices
                .iter()
                .map(|v| {
                    draw.part_to_aircraft
                        .transform_point3(DVec3::from(v.position.map(f64::from)))
                })
                .collect();
            let triangles = part
                .indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|t| t.map(|i| vertices[i as usize]))
                .collect();
            geometry.push((name.to_owned(), triangles));
        }
        assert!(!geometry.is_empty(), "{group}");
        Self(geometry)
    }

    pub(super) fn first(
        &self,
        cam: &AirframeCamera,
        size: [u32; 2],
        pixel: [f64; 2],
    ) -> Option<&str> {
        let (right, up, front) = cam.axes();
        let centre = DVec2::from(size.map(f64::from)) * 0.5;
        let focal = centre.y / (0.5 * cam.fov_y_deg.to_radians()).tan();
        let at =
            DVec2::from(pixel) - centre - DVec2::from_array(cam.shift_2x_px.map(f64::from)) * 0.5;
        let ray = front + (right * at.x - up * at.y) / focal;
        let eye = DVec3::from_array(cam.eye_m);
        self.0
            .iter()
            .filter_map(|(name, faces)| {
                let d = faces
                    .iter()
                    .filter_map(|&face| depth(eye, ray, face))
                    .min_by(f64::total_cmp)?;
                Some((d, name.as_str()))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, name)| name)
    }
}

#[test]
fn seat_back_and_folded_web_leave_the_ring_arcs_and_cover_exposed() {
    let seat = Assembly::collect(&AirframeArticulation::default(), "BucketSeat");
    let [(_, ls, l), (_, rs, r)] = super::wing_cameras();
    for q in [
        [232., 728.],
        [243., 720.5],
        [259., 714.8],
        [268., 713.2],
        [282., 716.2],
        [453., 607.],
        [461., 586.1],
        [472., 577.5],
        [347., 744.],
        [410.5, 692.],
        [430., 735.],
        [391., 741.],
    ] {
        assert_eq!(seat.first(&l, ls, q), Some("/Hardware"), "port {q:?}");
    }
    for q in [
        [91.5, 684.],
        [102., 682.9],
        [115., 688.2],
        [124.5, 705.5],
        [118.1, 715.6],
    ] {
        assert_eq!(seat.first(&r, rs, q), Some("/Hardware"), "starboard {q:?}");
    }
    for q in [[40., 718.], [90., 714.]] {
        assert!(
            matches!(seat.first(&r, rs, q), Some("/Stitching" | "/Webbing")),
            "starboard {q:?}"
        );
    }
}
