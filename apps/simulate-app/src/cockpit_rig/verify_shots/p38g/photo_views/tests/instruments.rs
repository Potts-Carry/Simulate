//! The supporting panel and the projected instruments occupy different
//! planes. Check the exposed edges and fasteners as well as dial centres.

use super::super::Z4986_CAMERA;
use super::{DVec2, DVec3, project, wing_cameras};
use sim_p38g::{P38MeshPrim, p38g_mesh_prims};

fn centre(part: &P38MeshPrim, select: impl Fn(DVec3) -> bool) -> DVec3 {
    let mut lo = DVec3::INFINITY;
    let mut hi = DVec3::NEG_INFINITY;
    for v in &part.vertices {
        let p = DVec3::from(v.position.map(f64::from));
        if select(p) {
            lo = lo.min(p);
            hi = hi.max(p);
        }
    }
    let origin = lo.midpoint(hi);
    assert!(origin.is_finite(), "missing feature on {}", part.prim_path);
    part.rest_to_aircraft.transform_point3(origin)
}

fn left_front(p: DVec3, left: [f64; 2], front: [f64; 2], limit: f64) {
    let (_, size, wing) = &wing_cameras()[0];
    for (camera, size, observed) in [(wing, *size, left), (&Z4986_CAMERA, [788, 619], front)] {
        let pixel = project(camera, size, p);
        assert!(
            pixel.distance(DVec2::from(observed)) < limit,
            "{p} at {pixel}, observed {observed:?}"
        );
    }
}

#[test]
fn the_compass_stands_out_on_its_bracket_in_both_plates() {
    let parts = p38g_mesh_prims();
    let piece = |suffix: &str| {
        parts
            .iter()
            .find(|p| p.prim_path.ends_with(suffix))
            .unwrap()
    };
    let screws = piece("/Compass/Screws");
    for (side, left, front) in [
        (-1., [209.7, 175.3], [495.4, 204.4]),
        (1., [245.5, 169.5], [541.4, 204.7]),
    ] {
        let head = centre(screws, |p| {
            p.x * side > 0.028 && p.z < -0.028 && p.y.abs() < 0.002
        });
        left_front(head, left, front, 1.2);
    }
    // The plate edge, aperture and rolled lip did not set the mounting plane.
    let glass = piece("/Compass/CoverGlass");
    let lip = centre(glass, |p| p.z < -0.018);
    left_front(lip, [227.3, 164.9], [517.5, 195.5], 3.1);
    let edge = centre(screws, |p| p.z < -0.040 && p.y.abs() < 0.003);
    left_front(edge, [228.8, 178.], [518.4, 210.7], 2.);
    let bracket = piece("/Compass/Bracket");
    let chin = centre(bracket, |p| p.y < 0.0025 && p.z < -0.054);
    left_front(chin, [228.4, 185.8], [518.8, 216.8], 2.3);
}

#[test]
fn the_seven_shelf_bores_and_both_visible_cheeks_fit_the_windscreen_return() {
    let parts = p38g_mesh_prims();
    let piece = |suffix: &str| {
        parts
            .iter()
            .find(|p| p.prim_path.ends_with(suffix))
            .unwrap()
    };
    let shelf = piece("/ArmorGlassFrame/Shelf");
    // Sample the two lips of each bore. The larger holes lie slightly
    // further forward and their centres appear higher in the scan.
    for (i, observed) in [
        [295., 179.6],
        [333.4, 181.],
        [371., 180.6],
        [408.4, 177.2],
        [446.9, 179.3],
        [484.5, 178.8],
        [523., 175.5],
    ]
    .into_iter()
    .enumerate()
    {
        let x = -0.002 + (i as f64 - 3.) * 0.041;
        let mid = centre(shelf, |v| {
            (v.x - x).abs() < 0.019 && v.y > 0.469 && v.y < 0.523
        });
        let pixel = project(&Z4986_CAMERA, [788, 619], mid);
        assert!(
            pixel.distance(DVec2::from(observed)) < 1.2,
            "shelf bore {i} at {pixel}"
        );
    }
    let views = wing_cameras();
    for (view, suffix, observed) in [
        (0, "/ArmorGlassFrame/Left", [99.5, 111.85]),
        (1, "/ArmorGlassFrame/Right", [482.97, 165.6]),
    ] {
        let cheek = piece(suffix);
        let axis = centre(cheek, |v| (v.y - 0.502).hypot(v.z - 0.689) < 0.019);
        let (_, size, camera) = &views[view];
        let pixel = project(camera, *size, axis);
        assert!(
            pixel.distance(DVec2::from(observed)) < 1.2,
            "{suffix} at {pixel}"
        );
    }
}

#[test]
fn the_same_two_posts_on_the_pictorial_dial_match_the_wing_and_frontal_plates() {
    let parts = p38g_mesh_prims();
    let markings = parts
        .iter()
        .find(|p| p.prim_path.ends_with("/ScaleEnamel"))
        .unwrap();
    for (sign, wing, front) in [
        (-1., [229.25, 209.9], [562.06, 233.21]),
        (1., [252.28, 205.82], [592.93, 231.77]),
    ] {
        let at = centre(markings, |v| v.z > -0.05 && sign * (v.x - 0.2554) > 0.);
        left_front(at, wing, front, 1.9);
    }
}

#[test]
fn the_two_small_pointer_tips_register_independently_of_their_bezels() {
    let parts = p38g_mesh_prims();
    let markings = parts
        .iter()
        .find(|p| p.prim_path.ends_with("/ScaleEnamel"))
        .unwrap();
    for (x, mark) in [(-0.0418, [387., 262.]), (0.2558, [574., 268.])] {
        let select = |p: DVec3| (p.x - x).abs() < 0.012 && p.z < -0.05;
        let upper = markings
            .vertices
            .iter()
            .map(|v| DVec3::from(v.position.map(f64::from)))
            .filter(|p| select(*p))
            .map(|p| p.z)
            .fold(f64::NEG_INFINITY, f64::max);
        let at = centre(markings, |p| select(p) && p.z > upper - 0.00035);
        let actual = project(&Z4986_CAMERA, [788, 619], at);
        assert!(actual.distance(DVec2::from(mark)) < 1.75, "{x} at {actual}");
    }
}

#[test]
fn the_vacuum_valve_projects_from_its_four_fasteners() {
    let parts = p38g_mesh_prims();
    let part = parts
        .iter()
        .find(|p| p.prim_path.ends_with("/Ferrules"))
        .unwrap();
    let face = centre(part, |p| p.x > 0.311 && p.z < -0.137 && p.y < -0.0244);
    let base = centre(part, |p| p.x > 0.311 && p.z < -0.137 && p.y > -0.01);
    for (p, xy) in [(face, [622.15, 316.95]), (base, [620.2, 311.55])] {
        let cam = project(&Z4986_CAMERA, [788, 619], p);
        assert!((cam - DVec2::from(xy)).length() < 1.1, "valve {p} at {cam}");
    }
}

// Trace the oblique ray between the two parallel polished faces. The
// near cheek is seen directly. The other lies beyond both interfaces.
fn apparent(eye: DVec3, target: DVec3, pane: &P38MeshPrim) -> DVec3 {
    let v = pane.vertices.first().unwrap();
    let normal = -pane
        .rest_to_aircraft
        .transform_vector3(DVec3::from(v.normal.map(f64::from)));
    let section = pane.vertices.iter().map(|p| {
        let v = pane
            .rest_to_aircraft
            .transform_point3(DVec3::from(p.position.map(f64::from)));
        normal.dot(v)
    });
    let back = section.clone().fold(f64::INFINITY, f64::min);
    let front = section.fold(f64::NEG_INFINITY, f64::max);
    assert!(normal.dot(eye) < back && front < normal.dot(target));
    let mut p = target;
    for _ in 0..6 {
        let cosine = (p - eye).normalize().dot(normal);
        let offset =
            (front - back) * (1. - cosine / (1.49_f64.powi(2) - 1. + cosine * cosine).sqrt());
        p = target - normal * offset;
    }
    p
}

#[test]
fn each_upright_has_two_slots_in_front_and_a_refracted_opening_on_the_far_wing() {
    let parts = p38g_mesh_prims();
    let piece = |suffix: &str| {
        parts
            .iter()
            .find(|p| p.prim_path.ends_with(suffix))
            .unwrap()
    };
    let glass = piece("/Canopy/BulletproofWindshield");
    let views = wing_cameras();
    for (far, suffix, observed, upper, lower) in [
        (
            1,
            "/ArmorGlassFrame/Left",
            [250.65, 126.65],
            [259., 118.],
            [262., 150.],
        ),
        (
            0,
            "/ArmorGlassFrame/Right",
            [329., 70.7],
            [556., 112.],
            [555., 143.],
        ),
    ] {
        let cheek = piece(suffix);
        let high = centre(cheek, |v| (v.y - 0.505).hypot(v.z - 0.723) < 0.016);
        let low = centre(cheek, |v| (v.y - 0.502).hypot(v.z - 0.689) < 0.016);
        for (axis, mark) in [(high, upper), (low, lower)] {
            let xy = project(&Z4986_CAMERA, [788, 619], axis);
            assert!(
                xy.distance(DVec2::from(mark)) < 3.,
                "{suffix} exposed at {xy}"
            );
        }
        let (_, size, camera) = &views[far];
        let p = apparent(DVec3::from(camera.eye_m), high, glass);
        let xy = project(camera, *size, p);
        assert!(
            xy.distance(DVec2::from(observed)) < 2.5,
            "{suffix} through glass at {xy}"
        );
    }
}

// The glazing can have the right silhouette and the wrong tangent.
// Hold the camera and the board still. A centre ray reflected at the
// polished surface must go back to the corresponding case.
fn reflected_ray(pane: &P38MeshPrim, pixel: DVec2) -> (DVec3, DVec3) {
    let camera = &Z4986_CAMERA;
    let eye = DVec3::from(camera.eye_m);
    let ray = super::visibility::scan_ray(camera, [788, 619], pixel).normalize();
    let matrix = pane.rest_to_aircraft;
    let (t, n) = pane
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .filter_map(|face| {
            let vertices = face.map(|i| &pane.vertices[i as usize]);
            let xyz =
                vertices.map(|v| matrix.transform_point3(DVec3::from(v.position.map(f64::from))));
            let (t, weights) = super::visibility::intersection(eye, ray, xyz)?;
            let normals =
                vertices.map(|v| matrix.transform_vector3(DVec3::from(v.normal.map(f64::from))));
            let [a, b, c] = normals;
            let sum = glam::DMat3::from_cols(a, b, c) * weights;
            Some((t, sum.normalize()))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .unwrap();
    (eye + ray * t, ray - 2. * ray.dot(n) * n)
}

#[test]
fn reflected_dials_constrain_the_slope_of_the_quarter_light() {
    let source: serde_json::Value = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../vehicles/p38g/design/cockpit_survey.json"
    )))
    .unwrap();
    let marks = source
        .pointer("/front/quarter_light/centres")
        .unwrap()
        .as_object()
        .unwrap();
    assert_eq!(marks.len(), 4);
    let parts = p38g_mesh_prims();
    let pane = parts
        .iter()
        .find(|p| p.prim_path.ends_with("/Glazing/Windscreen"))
        .unwrap();
    for (slot, pixel) in marks {
        let prefix = format!("/P38g/CockpitInterior/Instruments/{slot}/");
        let face = parts
            .iter()
            .find(|p| p.prim_path.starts_with(&prefix))
            .unwrap();
        let xy: [f64; 2] = serde_json::from_value(pixel.clone()).unwrap();
        let (point, reflection) = reflected_ray(pane, DVec2::from(xy));
        let target = centre(face, |_| true) - point;
        assert!(point.x < -0.20 && target.dot(reflection) > 0.);
        let miss = target.cross(reflection).length();
        assert!(miss < 0.001, "{slot} ray misses the spindle by {miss} m");
    }
}

// The upper end disappears behind a tube. Sample the visible shank
// between the tube and the edge of the lower mask.
#[test]
fn the_fixed_air_thermometer_hand_tracks_the_exposed_stroke() {
    let parts = p38g_mesh_prims();
    let blade = parts
        .iter()
        .find(|p| p.prim_path.ends_with("/Spindles/AirTemperatureHand"))
        .unwrap();
    let pixels: Vec<_> = blade
        .vertices
        .iter()
        .map(|v| {
            let w = blade
                .rest_to_aircraft
                .transform_point3(DVec3::from(v.position.map(f64::from)));
            project(&Z4986_CAMERA, [788, 619], w)
        })
        .collect();
    for (x, y) in [
        (471.8, 126.2),
        (472.85, 122.5),
        (473.4, 120.1),
        (474.3, 117.65),
        (475., 115.82),
    ] {
        let mut lo = f64::INFINITY;
        let mut hi = f64::NEG_INFINITY;
        for &[a, b, c] in blade.indices.as_chunks::<3>().0 {
            for (i, j) in [(a, b), (b, c), (c, a)] {
                let (p, q) = (pixels[i as usize], pixels[j as usize]);
                if (p.y > y) != (q.y > y) {
                    let px = p.lerp(q, (y - p.y) / (q.y - p.y)).x;
                    lo = lo.min(px);
                    hi = hi.max(px);
                }
            }
        }
        assert!((lo.midpoint(hi) - x).abs() < 0.95, "{y} spans {lo}..{hi}");
        assert!((0.49..1.5).contains(&(hi - lo)), "{y} spans {lo}..{hi}");
    }
}

// Sample the final transition to the pale background on 43-2285.
// These pixels are between the contour marks. A bright reflection
// on the lower binding can extend well into the stock.
#[test]
fn pressed_lower_edge_leaves_both_cutaways_open() {
    let parts = p38g_mesh_prims();
    let camera = super::super::camera::detached();
    let mut triangles = Vec::new();
    for p in parts.iter().filter(|p| {
        p.prim_path.ends_with("/InstrumentPanel/Board")
            || p.prim_path.ends_with("/InstrumentPanel/Binding")
    }) {
        let points = p
            .vertices
            .iter()
            .map(|v| {
                let local = DVec3::from(v.position.map(f64::from));
                project(
                    &camera,
                    [2068, 1394],
                    p.rest_to_aircraft.transform_point3(local),
                )
            })
            .collect::<Vec<_>>();
        triangles.extend(
            p.indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|t| t.map(|v| points[v as usize])),
        );
    }
    let covers = |q: DVec2| {
        triangles.iter().any(|&[a, b, c]| {
            let tests = [
                (b - a).perp_dot(q - a),
                (c - b).perp_dot(q - b),
                (a - c).perp_dot(q - c),
            ];
            tests.iter().all(|&v| v >= 0.) || tests.iter().all(|&v| v <= 0.)
        })
    };
    for (xy, normal) in [
        ([296.6, 1203.7], [0., 1.]),
        ([434.8, 1171.8], [0.71, 0.70]),
        ([532.2, 1138.0], [0., 1.]),
        ([611.4, 1170.8], [-0.72, 0.70]),
        ([727.6, 1212.7], [0.15, 0.99]),
        ([802.1, 1160.9], [0.86, 0.51]),
        ([832.6, 1091.8], [0.92, 0.4]),
        ([966., 990.2], [0., 1.]),
        ([1038., 991.8], [0., 1.]),
        ([1108.7, 1024.5], [-0.84, 0.55]),
        ([1132., 1068.5], [-0.88, 0.47]),
        ([1160.8, 1125.7], [-0.90, 0.44]),
        ([1298.5, 1218.5], [-0.02, 1.]),
        ([1481.2, 1219.2], [0., 1.]),
        ([1766.7, 1216.3], [0., 1.]),
    ] {
        let q = DVec2::from(xy);
        let step = DVec2::from(normal).normalize() * 3.5;
        assert!(covers(q - step) && !covers(q + step), "{q} along {step}");
    }
}
