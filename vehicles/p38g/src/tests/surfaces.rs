//! Markings, paint and surface blends of the built mesh.

use crate::{P38PartRole, p38g_mesh_prims, wing_station, wing_surface_point};

/// Flaps, ailerons, elevator and stabiliser carry the factory scheme like the wing: olive
/// drab on top, neutral gray underneath. Trim tabs are painted with their surface (no
/// source shows red tabs on a P-38G-13).
#[test]
fn control_surfaces_and_spinners_carry_the_factory_scheme() {
    let prims = p38g_mesh_prims();
    let colour = |path: &str| {
        prims
            .iter()
            .find(|p| p.prim_path == path)
            .map(|p| p.material.diffuse_rgb)
            .unwrap_or_else(|| panic!("no prim {path}"))
    };
    let (olive, gray) = (
        colour("/P38g/Wing/UpperOlive"),
        colour("/P38g/Wing/LowerGray"),
    );
    for surface in [
        "/P38g/Wing/FlapInboardLeft",
        "/P38g/Wing/FlapOutboardRight",
        "/P38g/Wing/AileronLeft",
        "/P38g/Wing/AileronRight",
        "/P38g/Empennage/Elevator",
        "/P38g/Empennage/HorizontalTail",
    ] {
        assert_eq!(colour(surface), olive, "{surface}");
        assert_eq!(colour(&format!("{surface}Underside")), gray, "{surface}");
    }
    for tab in prims.iter().filter(|p| p.prim_path.contains("TrimTab")) {
        assert_eq!(tab.material.diffuse_rgb, olive, "{}", tab.prim_path);
    }
    // The 339th FS painted its spinners with the airframe.
    for spinner in prims
        .iter()
        .filter(|p| p.role == P38PartRole::PropellerSpinner)
    {
        assert_eq!(spinner.material.diffuse_rgb, olive, "{}", spinner.prim_path);
    }
}

/// The wing-root fillets sit on the wing, never sunk through its upper skin (an
/// ellipsoid pushed through the wing showed as a saw-tooth along the root).
#[test]
fn wing_root_fillets_stay_on_the_wing_skin() {
    let prims = p38g_mesh_prims();
    let fillets = prims
        .iter()
        .find(|p| p.prim_path == "/P38g/Wing/KarmanFillets")
        .expect("fillets");
    for v in &fillets.vertices {
        let [x, y, z] = v.position;
        let (lead, trail, ..) = wing_station(x);
        let u = ((lead - y) / (lead - trail)).clamp(0.0, 1.0);
        let skin = wing_surface_point(x, u, true).z;
        assert!(
            z >= skin - 0.004,
            "fillet vertex {:?} is {:.3} m under the wing",
            v.position,
            skin - z
        );
    }
}

/// The rudders swing about their own vertical hinge line.
#[test]
fn rudders_hinge_on_their_vertical_hinge_line() {
    let prims = p38g_mesh_prims();
    let rudders: Vec<_> = prims
        .iter()
        .filter(|p| p.role == P38PartRole::Rudder)
        .collect();
    assert_eq!(rudders.len(), 2);
    for rudder in rudders {
        assert_eq!(
            rudder.custom_hinge_axis,
            Some(glam::DVec3::Z),
            "{}",
            rudder.prim_path
        );
    }
}

/// The drawn blades are the blades the propeller performance model flies: the planform
/// constants repeat `design/curtiss_electric_3b.json`.
#[test]
fn drawn_blades_follow_the_propeller_design_file() {
    use crate::articulated::{BLADE_CHORD_OVER_D, BLADE_THICKNESS_OVER_CHORD};
    let design: serde_json::Value =
        serde_json::from_str(include_str!("../../design/curtiss_electric_3b.json")).unwrap();
    let f = |a: &str, b: &str| design[a][b].as_f64().unwrap() as f32;
    assert_eq!(
        BLADE_CHORD_OVER_D,
        (
            f("chord_over_diameter", "base"),
            f("chord_over_diameter", "bulge"),
            f("chord_over_diameter", "tip_taper")
        )
    );
    assert_eq!(
        BLADE_THICKNESS_OVER_CHORD,
        (
            f("thickness_over_chord", "root"),
            f("thickness_over_chord", "tip")
        )
    );
    assert!(
        (design["diameter_in"].as_f64().unwrap() as f32 * 0.0254 - 2.0 * crate::PROP_RADIUS_M)
            .abs()
            < 0.002
    );
}

/// Metal parts reflect no more than their metal can: every chromed gear part stays at
/// chromium's normal-incidence reflectance.
#[test]
fn chromium_plate_reflects_like_chromium() {
    let prims = p38g_mesh_prims();
    let chromed: Vec<_> = prims
        .iter()
        .filter(|p| p.prim_path.starts_with("/P38g/Gear/") && p.material.metallic > 0.9)
        .collect();
    assert!(!chromed.is_empty(), "no chromed gear part");
    for part in chromed {
        for (channel, chromium) in part
            .material
            .diffuse_rgb
            .into_iter()
            .zip([0.549, 0.556, 0.554])
        {
            assert!(
                (channel - chromium).abs() < 0.005,
                "{}: {channel} vs {chromium}",
                part.prim_path
            );
        }
    }
}

#[test]
fn cooler_lips_leave_four_recessed_matrices_visible() {
    use glam::{Vec2, Vec3};
    let prims = p38g_mesh_prims();
    let front = |name: &str, eye: Vec2| {
        let part = prims.iter().find(|p| p.prim_path.ends_with(name)).unwrap();
        part.indices
            .as_chunks::<3>()
            .0
            .iter()
            .filter_map(|tri| {
                let [a, b, c] = tri.map(|index| Vec3::from(part.vertices[index as usize].position));
                let project = |p: Vec3| Vec2::new(p.x, p.z);
                let (u, v, q) = (project(b - a), project(c - a), eye - project(a));
                let area = u.perp_dot(v);
                if area.abs() < 1e-10 {
                    return None;
                }
                let (s, t) = (q.perp_dot(v) / area, u.perp_dot(q) / area);
                (s >= 0.0 && t >= 0.0 && s + t <= 1.0)
                    .then_some(a.y + s * (b.y - a.y) + t * (c.y - a.y))
            })
            .max_by(f32::total_cmp)
    };
    for side in [-1.0, 1.0] {
        for offset in [-0.075, 0.075] {
            let centre = Vec2::new(side * crate::stations::BOOM_X + offset, -0.51);
            let lip = front("ChinOilCoolerInletLips", centre + Vec2::new(0.065, 0.002)).unwrap();
            for x in [-0.04, 0.0, 0.04] {
                let ray = centre + Vec2::new(x, 0.007);
                assert!(front("ChinOilCoolerInletLips", ray).is_none());
                assert!(front("CoolerMatrixCores", ray).unwrap() < lip);
            }
        }
    }
}

#[test]
fn wheel_faces_meet_the_beads_inside_the_tyre_width() {
    use glam::Vec3;
    let prims = p38g_mesh_prims();
    for wheel in ["NoseWheel", "WheelLeft", "WheelRight"] {
        let tire = prims.iter().find(|p| p.prim_path.ends_with(wheel)).unwrap();
        let hub = prims
            .iter()
            .find(|p| p.prim_path == format!("{}Hub", tire.prim_path))
            .unwrap();
        assert_eq!(hub.rest_to_aircraft, tire.rest_to_aircraft);
        assert_eq!(hub.role, tire.role);
        let width = |p: &crate::P38MeshPrim| {
            p.vertices
                .iter()
                .map(|v| v.position[0].abs())
                .fold(0.0, f32::max)
        };
        assert!(width(hub) < width(tire));
        for sign in [-1.0, 1.0] {
            let bead = tire
                .vertices
                .iter()
                .map(|v| Vec3::from(v.position))
                .filter(|p| sign * p.x > 0.0)
                .min_by(|a, b| a.y.hypot(a.z).total_cmp(&b.y.hypot(b.z)))
                .unwrap();
            assert!(
                hub.vertices
                    .iter()
                    .any(|v| Vec3::from(v.position).distance(bead) < 1e-5)
            );
        }
    }
}

#[test]
fn tread_follows_the_axle_inside_the_drawn_diameter() {
    let parts = p38g_mesh_prims();
    let wheel = parts
        .iter()
        .find(|p| p.prim_path.ends_with("/NoseWheel"))
        .unwrap();
    let tread = parts
        .iter()
        .find(|p| p.prim_path.ends_with("/NoseWheelTread"))
        .unwrap();
    assert_eq!(wheel.role, tread.role);
    assert_eq!(wheel.rest_to_aircraft, tread.rest_to_aircraft);
    let crown = |p: &crate::P38MeshPrim| {
        p.vertices
            .iter()
            .map(|v| v.position[1].hypot(v.position[2]))
            .fold(0.0_f32, f32::max)
    };
    assert!((crown(tread) - 13.5 * crate::drawing::INCH_M).abs() < 0.0001);
    assert!((0.004..0.006).contains(&(crown(tread) - crown(wheel))));
}

#[test]
fn retractable_landing_light_sits_behind_wing_leading_edge() {
    use glam::Vec3;
    let prims = p38g_mesh_prims();
    for path in [
        "/P38g/Wing/LandingLightWell",
        "/P38g/Lights/LandingLightHousing",
        "/P38g/Lights/LandingLight",
    ] {
        let part = prims.iter().find(|p| p.prim_path == path).expect(path);
        assert!(!part.vertices.is_empty(), "{path}");
        for v in &part.vertices {
            let p = part
                .rest_to_aircraft
                .transform_point3(Vec3::from(v.position).as_dvec3())
                .as_vec3();
            let (le, te, ..) = wing_station(p.x);
            assert!(
                p.y < le - 0.05 && p.y > te,
                "{path} vertex {p:?} outside wing chord ({te:.3}..{le:.3})"
            );
        }
    }
}

#[test]
fn multi_livery_skins_produce_distinct_pbr_finishes() {
    use glam::Vec3;
    let prims = p38g_mesh_prims();
    let mv = crate::P38Skin::for_livery(&prims, crate::P38Livery::MissVirginia).unwrap();
    let bm = crate::P38Skin::for_livery(&prims, crate::P38Livery::BareMetal).unwrap();
    let gg = crate::P38Skin::for_livery(&prims, crate::P38Livery::GlacierGirl).unwrap();
    assert_eq!(
        crate::P38Livery::from_id("bare-metal"),
        Some(crate::P38Livery::BareMetal)
    );
    assert_eq!(
        crate::P38Livery::from_id("glacier-girl"),
        Some(crate::P38Livery::GlacierGirl)
    );
    let wing_q = crate::SkinQuery {
        part: "/P38g/Wing/UpperOlive",
        position: Vec3::new(3.8, -0.4, 0.35),
        normal: Vec3::Z,
        tangent: Vec3::X,
        bitangent: Vec3::Y,
        sky: 1.0,
        footprint_m: 0.004,
    };
    let nose_q = crate::SkinQuery {
        part: "/P38g/Gondola/NoseUpperDeck",
        position: Vec3::new(0.0, 2.2, 0.42),
        normal: Vec3::Z,
        tangent: Vec3::X,
        bitangent: Vec3::Y,
        sky: 1.0,
        footprint_m: 0.004,
    };
    let s_mv = mv.sample(&wing_q);
    let s_bm = bm.sample(&wing_q);
    let s_gg = gg.sample(&wing_q);
    assert!(s_bm.metallic > 0.7 && s_bm.roughness < 0.42, "{s_bm:?}");
    assert!(s_mv.metallic < 0.2 && s_gg.metallic < 0.2);
    // Bare-metal retains matte Olive Drab anti-glare ahead of the windscreen.
    let glare = bm.sample(&nose_q);
    assert!(glare.metallic < 0.05 && glare.roughness > 0.60, "{glare:?}");
    assert!(mv.marking_sites().len() > gg.marking_sites().len());
}

/// The Kollsman Type D-2 pitot-static mast mesh matches `syspack.json` and AAF
/// `FS-M-19-1492-A` (`WS 225 = -5.715 m`, static holes `28 in` aft of LE, `14-1/4 in`
/// below the lower wing skin).
#[test]
fn pitot_mesh_station_matches_syspack_and_fs_m_19_1492_a() {
    use crate::airframe::{
        PITOT_DROP_BELOW_SKIN_M, PITOT_STATIC_AFT_LE_M, PITOT_WS_M, pitot_and_static_model_m,
    };
    let manifest: serde_json::Value =
        serde_json::from_str(crate::p38g_package_source()).expect("syspack.json");
    let device = manifest["devices"]
        .as_array()
        .expect("devices")
        .iter()
        .find(|d| d["id"] == "pitot_static")
        .expect("pitot_static device");
    let read_vec = |key: &str| {
        let a = device["kind"]["PitotStatic"][key].as_array().expect(key);
        [
            a[0].as_f64().expect("x") as f32,
            a[1].as_f64().expect("y") as f32,
            a[2].as_f64().expect("z") as f32,
        ]
    };
    let pitot_frd = read_vec("pitot_body_m");
    let static_frd = read_vec("static_body_m");
    let (pitot_model, static_model) = pitot_and_static_model_m();
    // Model (+X right, +Y fwd, +Z up) -> FRD (+X fwd, +Y right, +Z down).
    let to_frd = |v: glam::Vec3| [v.y, v.x, -v.z];
    for (label, got, expected) in [
        ("pitot_body_m", pitot_frd, to_frd(pitot_model)),
        ("static_body_m", static_frd, to_frd(static_model)),
    ] {
        for i in 0..3 {
            assert!(
                (got[i] - expected[i]).abs() < 0.002,
                "{label}[{i}]: syspack {:.4} vs model {:.4}",
                got[i],
                expected[i]
            );
        }
    }
    assert!((pitot_frd[1] - PITOT_WS_M).abs() < 1e-4);
    let (lead_y, trail_y, ..) = wing_station(PITOT_WS_M);
    assert!(((lead_y - static_model.y) - PITOT_STATIC_AFT_LE_M).abs() < 1e-4);
    let u_static = (lead_y - static_model.y) / (lead_y - trail_y);
    let skin_z = wing_surface_point(PITOT_WS_M, u_static, false).z;
    assert!(((skin_z - static_model.z) - PITOT_DROP_BELOW_SKIN_M).abs() < 1e-4);

    // Check actual built PitotMast vertices hit the WS 225 station and forward tip.
    let prims = p38g_mesh_prims();
    let mast = prims
        .iter()
        .find(|p| p.prim_path == "/P38g/Wing/PitotMast")
        .expect("PitotMast");
    let (mut min_x, mut max_x, mut max_y, mut min_z) = (
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NEG_INFINITY,
        f32::INFINITY,
    );
    for v in &mast.vertices {
        min_x = min_x.min(v.position[0]);
        max_x = max_x.max(v.position[0]);
        max_y = max_y.max(v.position[1]);
        min_z = min_z.min(v.position[2]);
    }
    let mid_x = 0.5 * (min_x + max_x);
    assert!((mid_x - PITOT_WS_M).abs() < 0.002, "mast mid_x={mid_x:.4}");
    assert!(
        (max_y - pitot_model.y).abs() < 0.002,
        "mast tip_y={max_y:.4} vs {:.4}",
        pitot_model.y
    );
    assert!(
        (min_z - (pitot_model.z - 0.012)).abs() < 0.004,
        "mast min_z={min_z:.4} vs {:.4}",
        pitot_model.z
    );
}

#[test]
fn service_hardware_and_tail_fillets_are_built_and_properly_classified() {
    let prims = p38g_mesh_prims();
    for (path, painted) in [
        ("/P38g/Wing/FuelCaps", false),
        ("/P38g/Wing/FuelCapCollars", false),
        ("/P38g/Wing/WalkwayStrips", false),
        ("/P38g/Wing/ServiceDrains", false),
        ("/P38g/Wing/JackingPads", false),
        ("/P38g/Wing/TieDowns", false),
        ("/P38g/Wing/CoveSeals", true),
        ("/P38g/Booms/OilAccessDoors", true),
        ("/P38g/Booms/CoolantFillerCaps", false),
        ("/P38g/Booms/ServiceHardware", false),
        ("/P38g/Booms/ServiceDrains", false),
        ("/P38g/Powerplant/IntercoolerExitFlaps", true),
        ("/P38g/Powerplant/IntercoolerExitLouvers", false),
        ("/P38g/Gondola/GunCameraBezel", false),
        ("/P38g/Gondola/GunCameraLens", false),
        ("/P38g/Empennage/TailFillets", true),
        ("/P38g/Empennage/TailFilletsUnderside", true),
    ] {
        let prim = prims
            .iter()
            .find(|p| p.prim_path == path)
            .unwrap_or_else(|| panic!("missing prim {path}"));
        assert!(!prim.vertices.is_empty(), "empty prim {path}");
        assert_eq!(
            crate::P38Skin::paints(path),
            painted,
            "P38Skin::paints mismatch for {path}"
        );
    }
    // Tail fillets must stay strictly ahead of the elevator hinge line.
    for path in [
        "/P38g/Empennage/TailFillets",
        "/P38g/Empennage/TailFilletsUnderside",
    ] {
        let prim = prims.iter().find(|p| p.prim_path == path).expect(path);
        for v in &prim.vertices {
            assert!(
                v.position[1] >= crate::ELEVATOR_HINGE_Y + 0.005,
                "{path} intrudes past elevator hinge at {:?}",
                v.position
            );
        }
    }
}
