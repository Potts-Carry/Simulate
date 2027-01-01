//! A rocker that sinks into its plate does so where the plate is open.

use super::*;

const SURROUND: &str = "/C172/Cabin/InstrumentPanel/Surround/";
const ROCKER: &str = "AvionicsSwitch";
/// Pitch of the lines looked along, finer than a rib of the rocker is wide.
const PITCH_M: f64 = 0.0005;
/// How far before the rocker's back a line begins: past the plate, short of the control wheels.
const BEFORE_M: f64 = 0.03;

type Triangle = [DVec3; 3];

/// The fixed surround of the switches and the rocker as it stands at rest.
fn surround_and_rocker(model: &UsdAircraftAsset) -> [Vec<Triangle>; 2] {
    let mut found = [Vec::new(), Vec::new()];
    for part in model.parts() {
        let Some(name) = part.prim_path.strip_prefix(SURROUND) else {
            continue;
        };
        let place = |index: u32| {
            let at = Vec3::from(part.vertices[index as usize].position).as_dvec3();
            part.rest_to_aircraft.transform_point3(at)
        };
        let corners = part.indices.as_chunks::<3>().0;
        let triangles = corners.iter().map(|corner| corner.map(place));
        found[usize::from(name == ROCKER)].extend(triangles);
    }
    found
}

/// How far along `sight` from `from` the first of `triangles` is.
fn first_met(triangles: &[Triangle], from: DVec3, sight: DVec3) -> Option<f64> {
    let met = triangles.iter().filter_map(|&[a, b, c]| {
        let (ab, ac, off) = (b - a, c - a, from - a);
        let across = sight.cross(ac);
        let det = ab.dot(across);
        if det.abs() < 1e-16 {
            return None;
        }
        let along = off.cross(ab);
        let (u, v) = (off.dot(across) / det, sight.dot(along) / det);
        let ahead = ac.dot(along) / det;
        (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && ahead >= 0.0).then_some(ahead)
    });
    met.min_by(f64::total_cmp)
}

/// Lines square to the plate that meet the rocker, and how deep the worst covered one lies.
fn covered(surround: &[Triangle], rocker: &[Triangle], into: DVec3) -> (usize, usize, f64) {
    let right = DVec3::X;
    let up = right.cross(into).normalize();
    let corners = || rocker.iter().flatten();
    let span = |axis: DVec3| {
        let along = corners().map(|corner| corner.dot(axis));
        along.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), at| {
            (a.min(at), b.max(at))
        })
    };
    let ((left, to_right), (low, high), (_, back)) = (span(right), span(up), span(into));
    let steps = |from: f64, to: f64| (0..((to - from) / PITCH_M) as u32).map(f64::from);
    let (mut met, mut hidden, mut deepest) = (0, 0, 0.0_f64);
    for x in steps(left, to_right).map(|i| left + (i + 0.5) * PITCH_M) {
        for z in steps(low, high).map(|k| low + (k + 0.5) * PITCH_M) {
            let from = x * right + z * up + (back - BEFORE_M) * into;
            let Some(seen) = first_met(rocker, from, into) else {
                continue;
            };
            met += 1;
            if let Some(plate) = first_met(surround, from, into).filter(|plate| *plate < seen) {
                hidden += 1;
                deepest = deepest.max(seen - plate);
            }
        }
    }
    (met, hidden, deepest)
}

#[test]
fn the_avionics_switch_is_never_behind_its_plate() {
    let tails = [BuiltinAirframe::N642sp, BuiltinAirframe::N172sp];
    for (tail, airframe) in TAILS.into_iter().zip(tails) {
        let model = UsdAircraftAsset::builtin(airframe).unwrap();
        let [surround, rocker] = surround_and_rocker(&model);
        // The rocker's flat back is its largest face and lies along the plate.
        let faces = rocker.iter().map(|[a, b, c]| (b - a).cross(c - a));
        let back = faces.max_by(|a, b| a.length().total_cmp(&b.length()));
        let into = back.unwrap().normalize();
        assert!(into.y > 0.9, "{into}");

        let mut flight = flying(tail, false);
        for stands in [true, false] {
            assert_eq!(on(&flight)[2], stands);
            let prim = flight.cockpit_3d_scene().unwrap();
            let prim = prim.prim_index(&format!("{SURROUND}{ROCKER}")).unwrap();
            let thrown = poses(&flight).prim_transform(prim).unwrap();
            let rocker: Vec<_> = rocker
                .iter()
                .map(|corners| corners.map(|corner| thrown.transform_point3(corner)))
                .collect();
            let (met, hidden, deepest) = covered(&surround, &rocker, into);
            assert!(met > 1000, "only {met} lines meet the rocker");
            assert_eq!(
                hidden,
                0,
                "{tail}, on {stands}: {hidden} of {met} lines meet the plate first, up to {:.2} mm",
                deepest * 1e3
            );
            strike(&mut flight, KeyCode::Digit8);
        }
    }
}
