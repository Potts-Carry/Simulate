//! Match the visible envelope of the assembled bows. A single post
//! centreline misses the projecting lips of the sliding window guides.

use super::super::Z4986_CAMERA;
use super::{AirframeCamera, DVec2, DVec3, project, wing_cameras};

type Edge = [DVec2; 2];

enum Arch {
    Front,
    Inner(f64),
    Rear(f64),
}

impl Arch {
    fn spans(&self, points: &[DVec3; 3]) -> bool {
        let front = points.iter().any(|p| p.y > 0.28) && points.iter().any(|p| p.y < 0.405);
        match *self {
            Self::Front => front,
            Self::Inner(side) => front && points.iter().all(|p| p.x * side > 0.18),
            Self::Rear(side) => points
                .iter()
                .all(|p| (-0.42..-0.31).contains(&p.y) && p.x * side > 0.15),
        }
    }
}

fn outlines(camera: &AirframeCamera, size: [u32; 2], arch: Arch) -> Result<Vec<Edge>, String> {
    use sim_p38g::{P38MeshPrim, p38g_mesh_prims};
    let structural = |p: &P38MeshPrim| {
        matches!(
            p.prim_path.strip_prefix("/P38g/Canopy/"),
            Some(
                "Frames"
                    | "InteriorFrames"
                    | "AftBow/Weatherstrip"
                    | "Receivers"
                    | "BowSeals"
                    | "ForwardBow/Reveal"
                    | "ForwardBow/Bead"
            )
        )
    };
    let mut edges = Vec::new();
    for mesh in p38g_mesh_prims().iter().filter(|p| structural(p)) {
        let xyz: Vec<_> = mesh
            .vertices
            .iter()
            .map(|v| {
                mesh.rest_to_aircraft
                    .transform_point3(DVec3::from(v.position.map(f64::from)))
            })
            .collect();
        let (faces, tail) = mesh.indices.as_chunks::<3>();
        if !tail.is_empty() {
            return Err(format!("incomplete face in {}", mesh.prim_path));
        }
        for face in faces {
            let [Some(a), Some(b), Some(c)] = face.map(|i| xyz.get(i as usize).copied()) else {
                return Err(format!("invalid triangle {face:?} in {}", mesh.prim_path));
            };
            let points = [a, b, c];
            if !arch.spans(&points) {
                continue;
            }
            let [x, y, z] = points.map(|p| project(camera, size, p));
            edges.extend([[x, y], [y, z], [z, x]]);
        }
    }
    assert!(!edges.is_empty());
    Ok(edges)
}

fn signed_envelope(edges: &[Edge], p: DVec2, n: DVec2) -> f64 {
    let t = n.perp();
    let hit = edges
        .iter()
        .filter_map(|&[a, b]| {
            let u = (a - p).dot(t);
            let v = (b - p).dot(t);
            ((u >= 0.) != (v >= 0.)).then(|| (a.lerp(b, u / (u - v)) - p).dot(n))
        })
        .fold(f64::NEG_INFINITY, f64::max);
    assert!(hit.is_finite(), "frame missed normal through {p}");
    hit
}

fn observations(path: &str) -> Result<Vec<DVec2>, serde_json::Error> {
    let raw = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../vehicles/p38g/design/cockpit_survey.json"
    ));
    let source: serde_json::Value = serde_json::from_str(raw)?;
    let data: Vec<[f64; 2]> =
        serde_json::from_value(source.pointer(path).cloned().unwrap_or_default())?;
    Ok(data
        .into_iter()
        .skip(1)
        .step_by(2)
        .map(DVec2::from_array)
        .collect())
}

fn deviations(edges: &[Edge], points: &[DVec2], sign: f64) -> Vec<f64> {
    assert!(points.len() > 1);
    points
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let a = points.get(i.saturating_sub(1)).unwrap_or(p);
            let b = points.get(i + 1).unwrap_or(p);
            let normal = (*a - *b).perp().normalize() * sign;
            signed_envelope(edges, *p, normal)
        })
        .collect()
}

#[test]
fn withheld_bow_samples_register_in_each_board_camera() {
    let [left, right] = wing_cameras();
    let front = ("front", [788, 619], Z4986_CAMERA);
    for ((view, size, camera), limit, max) in
        [(left, 1.85, 3.8), (right, 1.65, 3.15), (front, 1.9, 4.95)]
    {
        let edges = outlines(&camera, size, Arch::Front).unwrap();
        let points = observations(&format!("/{view}/bow")).unwrap();
        let half = f64::from(size[0]) * 0.5;
        let mut sum = 0.;
        for sign in [-1., 1.] {
            let side: Vec<_> = points
                .iter()
                .copied()
                .filter(|p| (p.x - half).signum() == sign)
                .collect();
            for d in deviations(&edges, &side, sign) {
                assert!(d.abs() < max, "{view} bow misses by {d} px");
                sum += d * d;
            }
        }
        let rms = (sum / points.len() as f64).sqrt();
        assert!(rms < limit, "{view} withheld bow RMS {rms}");
    }
}

// The near side shows the painted return. The opposite wing sees the
// rolled edge across the recess, also visible from above in Z-4986.
// Compare the actual limits of all fixed parts including the sockets.
#[test]
fn both_edges_of_the_fore_bow_clear_the_window_in_three_views() {
    let [left, right] = wing_cameras();
    let front = ("front", [788, 619], Z4986_CAMERA);
    let check =
        |(name, size, camera): &(&str, [u32; 2], AirframeCamera), side, rows: &[[i32; 2]]| {
            let edges = outlines(camera, *size, Arch::Inner(side)).unwrap();
            let line = rows
                .iter()
                .map(|p| DVec2::from(p.map(f64::from)))
                .collect::<Vec<_>>();
            let errors = deviations(&edges, &line, -side);
            let sum = errors.iter().map(|r| r * r).sum::<f64>();
            let rms = (sum / line.len() as f64).sqrt();
            assert!(
                rms < 2.55 && errors.iter().all(|r| r.abs() < 4.4),
                "{name} side {side} inner lip errors {errors:?} px"
            );
        };
    let at_twenty = |start: i32, x: &[i32]| {
        x.iter()
            .copied()
            .zip((start..).step_by(20))
            .map(|(a, b)| [a, b])
            .collect::<Vec<_>>()
    };
    check(&left, -1., &at_twenty(140, &[56, 48, 40, 33, 25, 18]));
    check(&left, 1., &at_twenty(20, &[439, 452, 460, 467, 473]));
    check(
        &right,
        -1.,
        &at_twenty(80, &[137, 128, 119, 112, 106, 101, 96, 92, 90]),
    );
    check(&right, 1., &at_twenty(180, &[521, 531, 539, 546, 553, 560]));
    check(
        &front,
        -1.,
        &[
            [130, 160],
            [111, 200],
            [103, 220],
            [96, 240],
            [90, 260],
            [85, 280],
            [80, 300],
            [75, 320],
        ],
    );
    check(
        &front,
        1.,
        &[
            [669, 120],
            [677, 140],
            [691, 160],
            [714, 200],
            [721, 220],
            [729, 240],
            [737, 260],
        ],
    );
}

#[test]
fn rear_channel_follows_port_edge_and_clears_starboard_belt() {
    let [(_, size, left), (_, opposite, right)] = wing_cameras();
    let port = outlines(&left, size, Arch::Rear(-1.)).unwrap();
    let points = observations("/aft_observations/left").unwrap();
    let gaps = deviations(&port, &points, -1.);
    for d in gaps {
        assert!(d.abs() < 15., "port aft post {d} px")
    }
    let other = outlines(&right, opposite, Arch::Rear(1.)).unwrap();
    for y in [662., 710., 756.] {
        let d = signed_envelope(&other, DVec2::new(0., y), DVec2::X);
        assert!(d < 3., "aft post masks {d} px at y={y}");
    }
}

#[test]
fn integer_sensor_cuts_preserve_the_optical_axis_without_rescaling() {
    let [left, right] = wing_cameras();
    for (_, scan, camera) in [left, right, ("front", [788, 619], Z4986_CAMERA)] {
        let sensor = camera.target(scan);
        let output = scan.map(|n| 2 * n);
        let offset = camera.crop_origin(sensor, output).unwrap();
        let axis = DVec3::from_array(camera.eye_m) + camera.axes().2;
        let centre = project(&camera, scan, axis) * 2.;
        let screen = DVec2::from(sensor.map(f64::from)) * 0.5 - DVec2::from(offset.map(f64::from));
        assert!(screen.distance(centre) < 1e-7);
        assert!(camera.crop_origin(scan, output).is_err());
    }
}

fn check_far_sash(edges: &[Edge], view: &str, sample: &serde_json::Value) {
    for (key, sign) in [("sash_far_top", -1.), ("sash_far_bottom", 1.)] {
        let points: Vec<[f64; 2]> = serde_json::from_value(sample[key].clone()).unwrap();
        let a = DVec2::from(*points.first().unwrap());
        let b = DVec2::from(*points.last().unwrap());
        let n = (b - a).perp().normalize() * sign;
        let mut sum = 0.;
        for &p in &points {
            let d = signed_envelope(edges, p.into(), n);
            assert!(d.abs() < 3.5, "{view} {key} at {p:?}, gap {d}");
            sum += d * d;
        }
        let rms = (sum / points.len() as f64).sqrt();
        assert!(rms < 1.95, "{view} {key} rms {rms}");
    }
}

struct WingProjection {
    near: Vec<Edge>,
    far: Vec<Edge>,
    tips: Vec<DVec3>,
    button: DVec3,
}

// A small translation along the curved guide changes the foreground
// occlusion much more than the dial registration in the distance.
fn projected_geometry(
    asset: &sim_maplibre::UsdAircraftAsset,
    size: [u32; 2],
    camera: &AirframeCamera,
    right: bool,
) -> Option<WingProjection> {
    let mut state = sim_core::AirframeArticulation::default();
    super::super::wing_controls(&mut state, right);
    let sash = if right {
        "/SashRight/Bead"
    } else {
        "/SashLeft/Bead"
    };
    let opposite = if right { "/SashLeft/" } else { "/SashRight/" };
    let mut near = Vec::new();
    let mut far = Vec::new();
    let mut keys = Vec::new();
    let mut cap = Vec::new();
    for draw in asset.evaluate_draws(&state, sim_maplibre::SlotCameraRole::PilotEye) {
        let part = asset.parts().get(draw.part_index)?;
        let vertices = part.vertices.iter().map(|v| {
            draw.part_to_aircraft
                .transform_point3(DVec3::from(v.position.map(f64::from)))
        });
        let foreground = part.prim_path.ends_with(sash);
        // These samples follow the upper channel of the far window.
        // Both diagonals continue below its lower lip into the sill.
        let header = part.prim_path.contains(opposite) && !part.prim_path.contains("/Cross");
        if foreground || header {
            let edges = if foreground { &mut near } else { &mut far };
            let uv: Vec<_> = vertices.map(|p| project(camera, size, p)).collect();
            for face in part.indices.as_chunks::<3>().0 {
                let [Some(a), Some(b), Some(c)] = face.map(|i| uv.get(i as usize).copied()) else {
                    return None;
                };
                edges.extend([[a, b], [b, c], [c, a]]);
            }
        } else if part.prim_path.ends_with("/RadioKeys") {
            keys.extend(vertices);
        } else if part.prim_path.ends_with("/LightingButton") {
            cap.extend(vertices);
        }
    }
    // Separate the cylinders by their physical gaps. Mesh resolution
    // and the draw order need not be identical across LODs.
    keys.sort_by(|a, b| b.y.total_cmp(&a.y));
    let mut tips = Vec::new();
    for key in keys.chunk_by(|a, b| a.y - b.y < 0.0045) {
        let end = key.iter().map(|p| p.z).fold(f64::NEG_INFINITY, f64::max);
        let rim = key.iter().filter(|p| p.z > end - 0.0019);
        let (lo, hi) = rim.fold(
            (DVec3::splat(f64::INFINITY), DVec3::splat(f64::NEG_INFINITY)),
            |(lo, hi), p| (lo.min(*p), hi.max(*p)),
        );
        tips.push((lo + hi) * 0.5);
    }
    let button = cap.into_iter().max_by(|a, b| a.z.total_cmp(&b.z))?;
    Some(WingProjection {
        near,
        far,
        tips,
        button,
    })
}

#[test]
fn window_beads_and_radio_keys_share_the_camera_and_clear_one_another() {
    let asset = sim_maplibre::UsdAircraftAsset::p38g_shared().unwrap();
    let raw = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../vehicles/p38g/design/cockpit_survey.json"
    ));
    let survey: serde_json::Value = serde_json::from_str(raw).unwrap();
    for (i, (view, size, camera)) in wing_cameras().into_iter().enumerate() {
        let WingProjection {
            near: edges,
            far,
            tips: mut crowns,
            button,
        } = projected_geometry(&asset, size, &camera, i == 1).unwrap();
        check_far_sash(&far, view, &survey[view]);
        let points: Vec<[f64; 2]> =
            serde_json::from_value(survey[view]["sash_bead"].clone()).unwrap();
        let normal = (DVec2::from(points[0]) - DVec2::from(*points.last().unwrap()))
            .perp()
            .normalize();
        let mut sum = 0.;
        for p in &points {
            let distance = signed_envelope(&edges, DVec2::from(*p), normal);
            assert!(distance.abs() < 3.2, "{view} at {p:?}, gap {distance}");
            sum += distance * distance;
        }
        let rms = (sum / points.len() as f64).sqrt();
        assert!(rms < [0.8, 1.6][i], "{view} sash rms {rms}");
        assert_eq!(crowns.len(), 5);
        crowns.push(button);
        for (centre, key) in crowns.into_iter().zip([
            "radio_fore",
            "radio_second",
            "radio_third",
            "radio_fourth",
            "radio_fifth",
            "lighting_cap",
        ]) {
            let measurements = if key == "radio_fore" {
                "wing_ties"
            } else {
                "wing_checks"
            };
            let uv: [f64; 2] =
                serde_json::from_value(survey[measurements][key][i].clone()).unwrap();
            let p = project(&camera, size, centre);
            assert!(
                p.distance(uv.into()) < 2.25,
                "{key} in {view} at {p}, want {uv:?}"
            );
            if i == 1 {
                let gap = signed_envelope(&edges, p, normal);
                assert!(gap < -2., "{view} bead obscures {key}, gap {gap}");
            }
        }
    }
}
