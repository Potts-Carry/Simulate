//! The screens of N642SP's glass panel, dark until avionics light them.

use glam::Vec3;
use sim_core::AirframeArticulation;

use super::{BuiltinAirframe, PartRole, PartSurface, TestError, UsdAircraftAsset, pose};
use crate::usd_aircraft::WindowLight;

const UNITS: &str = "/C172/Cabin/InstrumentPanel/Avionics";

/// Each screen with the pixels of its picture and the faces it is cut into.
const SCREENS: [(&str, [u32; 2], usize); 5] = [
    ("main_display", [1280, 768], 4),
    ("navigator", [600, 287], 1),
    ("second_radio", [480, 127], 1),
    ("standby_display", [640, 478], 1),
    ("transponder", [600, 124], 1),
];

#[test]
fn n642sp_has_five_dark_screens_and_only_the_shared_compass() -> Result<(), TestError> {
    let asset = UsdAircraftAsset::builtin(BuiltinAirframe::N642sp)?;
    let parts = asset.parts();
    assert!(parts.iter().all(|part| {
        (!part.prim_path.contains("/Instruments/")
            || part.prim_path.contains("/glareshield/compass"))
            && !matches!(part.role, PartRole::NavReadout(_))
            && !part.prim_path.contains("/Radios/")
            && !part.prim_path.ends_with("/InstrumentInsert")
    }));
    for path in [
        "/Instruments/glareshield/compass",
        "/Placards/Registration",
        "/Placards/Master",
    ] {
        assert!(
            parts.iter().any(|part| part.prim_path.ends_with(path)
                && matches!(part.surface, PartSurface::Display { .. })),
            "{path}"
        );
    }
    let sizes = SCREENS.map(|(name, size, _)| (name, size));
    assert_eq!(asset.live_screens().collect::<Vec<_>>(), sizes);
    for (name, _, count) in SCREENS {
        let faces: Vec<_> = asset.live_screen_faces(name).collect();
        assert_eq!(faces.len(), count, "{name}");
        for (face, _) in faces {
            let path = &face.prim_path;
            assert!(
                path.starts_with(UNITS) && path.ends_with("/Screen"),
                "{path}"
            );
            assert_eq!((face.vertices.len(), face.indices.len()), (4, 6), "{path}");
            assert_eq!(face.material.emissive_rgb, [0.; 3]);
            let unlit = |v: &crate::usd_aircraft::UsdMeshVertex| {
                v.occlusion == 1. && v.window == WindowLight::NONE
            };
            assert!(face.vertices.iter().all(unlit), "{path}");
            assert!(pose(&asset, &AirframeArticulation::default(), path)?.is_finite());
            // The picture is upright: its columns run to starboard and its rows down.
            let rest = face.rest_to_aircraft.as_mat4();
            for (a, b) in face
                .vertices
                .iter()
                .flat_map(|a| face.vertices.iter().map(move |b| (a, b)))
            {
                let way = rest.transform_vector3(Vec3::from(b.position) - Vec3::from(a.position));
                assert!(b.uv[0] <= a.uv[0] || way.x > 0., "{path}");
                assert!(b.uv[1] <= a.uv[1] || way.z < 0., "{path}");
            }
        }
    }
    let wheel = format!("{UNITS}/ModeController/PitchWheel");
    assert!(pose(&asset, &AirframeArticulation::default(), &wheel)?.is_finite());
    Ok(())
}
