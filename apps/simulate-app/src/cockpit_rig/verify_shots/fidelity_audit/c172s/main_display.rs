//! The declared close-up of N642SP's main display: its picture, and whether its aim holds the
//! whole unit with nothing in front.

use std::path::Path;

use glam::{DVec2, DVec3, Vec3};
use sim_core::{CameraMount, VirtualCameraPlacement, VirtualCameraSpec};
use sim_maplibre::{BuiltinAirframe, PartRole, UsdAircraftAsset, UsdMeshPart};

use super::super::super::vehicle_views::draw_camera;
use super::super::model_to_body;
use super::{AppSimError, FreeFlightVehicle, SHOT_SIZE, VerifyHarness};
use crate::flight::Flight;

/// How the paths of the unit's parts begin. Those of its screen, which is cut into faces, go on
/// with the face's column and row.
const UNIT: &str = "/C172/Cabin/InstrumentPanel/Avionics/MainDisplay";

fn spec(flight: &Flight) -> Result<VirtualCameraSpec, AppSimError> {
    flight
        .vehicle_cameras()
        .iter()
        .find(|spec| spec.id == "main_display")
        .cloned()
        .ok_or_else(|| AppSimError::Screenshot {
            detail: "missing main display view".to_owned(),
        })
}

/// Capture the declared close-up at the same position used by the view selector.
pub(super) fn draw(h: &mut VerifyHarness, dir: &Path) -> Result<(), AppSimError> {
    let spec = spec(&h.flight)?;
    let (body, _) = h.rig.supervisor().active_virtual_camera_on_body(None);
    let camera = h.flight.virtual_camera(body, &spec);
    draw_camera(h, |_| camera, &dir.join("main_display.png"))
}

/// The corners of every triangle of `part`, in the camera's axes.
fn triangles<'a>(
    part: &'a UsdMeshPart,
    mount: &'a CameraMount,
) -> impl Iterator<Item = [DVec3; 3]> + 'a {
    let place = |index: u32| {
        let vertex = part.vertices.get(usize::try_from(index).ok()?)?.position;
        let model = part
            .rest_to_aircraft
            .transform_point3(Vec3::from(vertex).as_dvec3());
        Some(mount.body_to_camera * (model_to_body(model) - mount.offset_body_m))
    };
    part.indices
        .as_chunks::<3>()
        .0
        .iter()
        .filter_map(move |&[a, b, c]| Some([place(a)?, place(b)?, place(c)?]))
}

/// Whether the line of sight to `seen` passes through `triangle` before it gets there.
fn hides([a, b, c]: [DVec3; 3], seen: DVec3) -> bool {
    let (ab, ac) = (b - a, c - a);
    let across = seen.cross(ac);
    let det = ab.dot(across);
    if det.abs() < 1e-15 {
        return false;
    }
    let u = -a.dot(across) / det;
    let along = (-a).cross(ab);
    let v = seen.dot(along) / det;
    let way = ac.dot(along) / det;
    u >= 0.0 && v >= 0.0 && u + v <= 1.0 && way > 0.0 && way < 0.99
}

#[test]
fn the_main_display_fills_its_view_and_nothing_stands_before_it() -> Result<(), AppSimError> {
    let mut flight = Flight::new()?;
    flight.select_vehicle(FreeFlightVehicle::JsbsimC172)?;
    let spec = spec(&flight)?;
    let VirtualCameraPlacement::BodyMounted(mount) = spec.placement else {
        panic!("the view is not fixed to the airframe");
    };
    let asset = UsdAircraftAsset::builtin(BuiltinAirframe::N642sp)?;
    let (unit, others): (Vec<_>, Vec<_>) = asset
        .parts()
        .iter()
        .partition(|part| part.prim_path.starts_with(UNIT));
    let front: Vec<DVec3> = unit
        .iter()
        .filter(|part| {
            let (_, name) = part.prim_path[UNIT.len()..].split_once('/').unwrap();
            ["Bezel", "Screen", "Keys/", "KnobLeft/", "KnobRight/"]
                .iter()
                .any(|start| name.starts_with(start))
        })
        .flat_map(|part| triangles(part, &mount).flatten())
        .collect();

    let lens = spec.base_intrinsics;
    let half_height = 0.5 * f64::from(lens.height) / lens.fy;
    let half_width = half_height * f64::from(SHOT_SIZE[0]) / f64::from(SHOT_SIZE[1]);
    let (low, high) = front.iter().fold(
        (DVec2::INFINITY, DVec2::NEG_INFINITY),
        |(low, high), &seen| {
            assert!(seen.z < 0.0, "behind the camera: {seen}");
            let at = DVec2::new(seen.x / half_width, seen.y / half_height) / -seen.z;
            (low.min(at), high.max(at))
        },
    );
    assert!(
        low.min_element() > -1.0 && high.max_element() < 1.0,
        "cut off by the picture's edge: {low} to {high}"
    );
    assert!(high.y - low.y > 1.8, "fills too little: {low} to {high}");

    let opaque: Vec<_> = others
        .iter()
        .filter(|part| part.material.opacity > 0.9 && part.role != PartRole::PilotFigure)
        .collect();
    for seen in front.iter().step_by(front.len() / 60) {
        let before = opaque
            .iter()
            .find(|part| triangles(part, &mount).any(|corners| hides(corners, *seen)));
        assert_eq!(before.map(|part| part.prim_path.as_str()), None);
    }
    Ok(())
}
