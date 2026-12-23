mod bays;
mod calibration;
mod cockpit_stations;
mod facing;
mod silhouette;
mod surfaces;

use crate::{
    P38PartRole, p38g_cockpit_contract, p38g_mesh_prims, p38g_package_source, p38g_usda,
    three_view_gondola_outline_x, three_view_wing_leading_y, three_view_wing_trailing_y,
};

#[test]
fn powerplant_and_cockpit_reservation_prims_are_present() {
    let prims = p38g_mesh_prims();
    for expected in [
        "/P38g/Powerplant/ReductionGearCastings",
        "/P38g/Powerplant/ExhaustManifoldShrouds",
        "/P38g/Powerplant/ExhaustCollectors",
        "/P38g/Powerplant/TurboHousings",
        "/P38g/Powerplant/TurboNozzleBoxes",
        "/P38g/Powerplant/TurboBucketWheels",
        "/P38g/Powerplant/RadiatorScoops",
        "/P38g/Powerplant/ChinOilCoolerScoops",
        "/P38g/Powerplant/ChinOilCoolerInletLips",
        "/P38g/Powerplant/CoolerMatrixCores",
        "/P38g/CockpitInterior/TubAndBulkheads",
        "/P38g/CockpitInterior/InstrumentPanel/Board",
        "/P38g/CockpitInterior/ControlWheel",
    ] {
        assert!(
            prims.iter().any(|p| p.prim_path == expected),
            "missing prim {expected}"
        );
    }

    // The turbocharged G exhausts through its turbos; it has no ejector stacks.
    assert!(!prims.iter().any(|p| p.prim_path.contains("Ejector")));

    let contract = p38g_cockpit_contract();
    assert_eq!(contract.bulkheads.len(), 6);
    assert!(
        prims
            .iter()
            .any(|p| p.prim_path == contract.main_instrument_panel.prim_path
                && p.role == P38PartRole::CabinInterior)
    );
    let widest = three_view_gondola_outline_x(crate::drawing::fs_to_y(120.0));
    assert!(
        (widest / crate::drawing::INCH_M - 18.995).abs() < 0.01,
        "{widest}"
    );
    assert!(three_view_wing_leading_y(0.0) > three_view_wing_trailing_y(0.0));
}

#[test]
fn openusd_stage_and_package_manifest_export_cleanly() -> Result<(), Box<dyn std::error::Error>> {
    use openusd::sdf::{AbstractData, Path, Value};

    assert!(p38g_package_source().contains("Lockheed P-38G-13-LO Lightning"));
    let stage = openusd::usda::parse(&p38g_usda()?)?;
    let default = stage.get_field(&Path::new("/")?, "defaultPrim")?;
    assert!(matches!(default.as_ref(), Value::Token(t) if t.as_str() == "P38g"));
    for (idx, prim) in p38g_mesh_prims().iter().enumerate() {
        let name = prim
            .prim_path
            .trim_start_matches("/P38g/")
            .replace('/', "_");
        let mesh = format!("/P38g/{name}");
        let mat = format!("{mesh}/Mat_{idx}");
        for (property, field, target) in [
            (
                format!("{mesh}.material:binding"),
                "targetPaths",
                mat.clone(),
            ),
            (
                format!("{mat}.outputs:surface"),
                "connectionPaths",
                format!("{mat}/Surface.outputs:surface"),
            ),
        ] {
            let paths = stage.get_field(&Path::new(&property)?, field)?;
            let expected = Path::new(&target)?;
            assert!(stage.has_spec(&expected));
            assert!(
                matches!(paths.as_ref(), Value::PathListOp(op) if op.explicit_items == [expected]),
                "{property}"
            );
        }
        // Check the actual serialized data. Thin punched lips and small
        // rotations about offset axes can vanish with rounded coordinates.
        let attr = |name: &str| Path::new(&format!("{mesh}.{name}"));
        let points = stage.get_field(&attr("points")?, "default")?;
        let Value::Vec3fVec(points) = points.as_ref() else {
            return Err(format!("missing points in {mesh}").into());
        };
        assert_eq!(points.len(), prim.vertices.len());
        for (p, v) in points.iter().zip(&prim.vertices) {
            assert_eq!([p.x, p.y, p.z], v.position, "{mesh}");
        }
        let transform = stage.get_field(&attr("xformOp:transform")?, "default")?;
        assert!(
            matches!(transform.as_ref(), Value::Matrix4d(m) if m.0 == prim.rest_to_aircraft.to_cols_array()),
            "{mesh}"
        );
        for (i, j) in prim.control_joints.iter().enumerate() {
            for (key, v) in [("origin", j.origin_m), ("axis", j.axis)] {
                let d = stage.get_field(&attr(&format!("sim:control{i}:{key}"))?, "default")?;
                assert!(
                    matches!(d.as_ref(), Value::Vec3d(p) if [p.x,p.y,p.z] == v.map(f64::from)),
                    "{mesh}"
                );
            }
            for (key, input) in [("rest", j.rest), ("perUnit", j.per_unit)] {
                let d = stage.get_field(&attr(&format!("sim:control{i}:{key}"))?, "default")?;
                assert_eq!(d.as_ref(), &Value::Double(f64::from(input)), "{mesh}");
            }
        }
        let visibility = stage.try_field(&Path::new(&format!("{mesh}.visibility"))?, "default")?;
        assert_eq!(
            matches!(visibility.as_deref(), Some(Value::Token(t)) if t.as_str() == "invisible"),
            prim.role == P38PartRole::PropellerDisc
        );
    }
    Ok(())
}
