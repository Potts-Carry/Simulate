//! Three-crew flight-deck eyepoint sightlines, dial visibility, mission
//! cabin center-aisle & headroom clearance, observer bubble-dome sightlines, mission
//! artwork bindings, and outer-fuselage mould-line containment verification.

use glam::Vec3;

use crate::cabin_contract::{CABIN_FLOOR_WL_IN, wp3d_cockpit_contract};
use crate::drawing::{station_to_m, x_to_bl, y_to_fs, z_to_wl};
use crate::mesh::{Wp3dMeshPrim, Wp3dPartRole};
use crate::stations::{PORT_CABIN_WINDOWS, STARBOARD_CABIN_WINDOWS};
use crate::tests::assert_inside_skin;
use crate::wp3d_mesh_prims;

fn world_verts(prim: &Wp3dMeshPrim) -> Vec<Vec3> {
    prim.vertices
        .iter()
        .map(|v| {
            prim.rest_to_aircraft
                .transform_point3(Vec3::from(v.position).as_dvec3())
                .as_vec3()
        })
        .collect()
}

/// Moller-Trumbore ray-triangle hit distance `t` if `t in (t_min, t_max)`.
fn ray_tri_hit(
    orig: Vec3,
    dir: Vec3,
    a: Vec3,
    b: Vec3,
    c: Vec3,
    t_min: f32,
    t_max: f32,
) -> Option<f32> {
    let e1 = b - a;
    let e2 = c - a;
    let h = dir.cross(e2);
    let det = e1.dot(h);
    if det.abs() < 1e-8 {
        return None;
    }
    let inv_det = 1.0 / det;
    let s = orig - a;
    let u = inv_det * s.dot(h);
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = s.cross(e1);
    let v = inv_det * dir.dot(q);
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = inv_det * e2.dot(q);
    if t > t_min && t < t_max {
        Some(t)
    } else {
        None
    }
}

fn first_opaque_hit(
    prims: &[Wp3dMeshPrim],
    orig: Vec3,
    dir: Vec3,
    t_min: f32,
    t_max: f32,
    skip: impl Fn(&Wp3dMeshPrim) -> bool,
) -> Option<(String, f32)> {
    let mut best: Option<(String, f32)> = None;
    for prim in prims {
        if skip(prim) {
            continue;
        }
        let pts = world_verts(prim);
        for &[i0, i1, i2] in prim.indices.as_chunks::<3>().0 {
            if let (Some(&a), Some(&b), Some(&c)) = (
                pts.get(i0 as usize),
                pts.get(i1 as usize),
                pts.get(i2 as usize),
            ) && let Some(t) = ray_tri_hit(orig, dir, a, b, c, t_min, t_max)
                && best.as_ref().is_none_or(|(_, bt)| t < *bt)
            {
                best = Some((prim.prim_path.clone(), t));
            }
        }
    }
    best
}

/// Glass, crew, turning blades, and small fittings that do not block a crew sightline.
fn seen_past(p: &Wp3dMeshPrim) -> bool {
    matches!(
        p.role,
        Wp3dPartRole::CabinGlass
            | Wp3dPartRole::PilotFigure
            | Wp3dPartRole::PropellerDisc
            | Wp3dPartRole::PropellerBlades
    ) || p.prim_path.contains("Wiper")
        || p.prim_path.contains("SunVisor")
        || p.prim_path.contains("/Compass/")
        || p.prim_path.contains("magnetic_compass")
}

#[test]
fn three_crew_eyepoints_see_out_windscreens_and_read_every_dial() {
    let prims = wp3d_mesh_prims();
    let contract = wp3d_cockpit_contract();

    // Captain and co-pilot straight-ahead horizon sightlines pass cleanly out their windscreens.
    for crew in &contract.crew_stations {
        let eye = Vec3::from(crew.design_eyepoint_m);
        // The engineer sits lower and looks up over the glareshield (`cockpit_01`).
        let dir = if crew.role_name == "FlightEngineer" {
            Vec3::new(0.0, 1.0, 0.09).normalize()
        } else {
            Vec3::new(0.0, 1.0, 0.04).normalize()
        };
        let hit = first_opaque_hit(&prims, eye, dir, 0.15, 25.0, seen_past);
        assert!(
            hit.is_none(),
            "{} forward windscreen sightline blocked by {:?}",
            crew.role_name,
            hit
        );
    }

    // Every dial and display sits ahead of its reader's eyes and faces them.
    let live_dials: Vec<&Wp3dMeshPrim> = prims
        .iter()
        .filter(|p| {
            p.role == Wp3dPartRole::DisplaySurface
                && p.prim_path.starts_with("/Wp3d/FlightDeck/InstrumentPanel/")
                && !p.prim_path.ends_with("/empty")
        })
        .collect();
    assert_eq!(
        live_dials.len(),
        41,
        "expected 41 dials and displays, got {}",
        live_dials.len()
    );

    let captain_eye = Vec3::from(contract.crew_stations[0].design_eyepoint_m);
    let copilot_eye = Vec3::from(contract.crew_stations[1].design_eyepoint_m);
    let fe_eye = Vec3::from(contract.crew_stations[2].design_eyepoint_m);
    for dial in live_dials {
        let pts = world_verts(dial);
        let center = pts.iter().copied().sum::<Vec3>() / pts.len().max(1) as f32;
        let viewer = if dial.prim_path.contains("engine_") || dial.prim_path.contains("fuel_qty") {
            fe_eye
        } else if center.x > 0.3 {
            copilot_eye
        } else {
            captain_eye
        };
        assert!(
            center.y > viewer.y + 0.35,
            "dial {} must sit ahead of crew",
            dial.prim_path
        );
        let to_eye = (viewer - center).normalize();
        let nrm = dial
            .vertices
            .first()
            .map(|v| {
                dial.rest_to_aircraft
                    .transform_vector3(Vec3::from(v.normal).as_dvec3())
                    .as_vec3()
                    .normalize_or_zero()
            })
            .unwrap_or(Vec3::NEG_Y);
        assert!(
            nrm.dot(to_eye) > 0.35,
            "dial {} normal {nrm:?} does not face crew ({to_eye:?})",
            dial.prim_path
        );
    }
}

#[test]
fn mission_cabin_aisle_headroom_bubble_sightlines_and_artwork_bindings_hold() {
    let prims = wp3d_mesh_prims();
    // All 4 scientific mission artwork keys + 3 flight-deck artwork keys bound on DisplaySurface.
    for key in [
        "flight_director_profile",
        "weather_radar_ppi",
        "doppler_tdr_console",
        "avaps_dropsonde_display",
        "master_caution_annunciator",
        "afcs_autopilot_panel",
    ] {
        assert!(
            prims
                .iter()
                .any(|p| p.role == Wp3dPartRole::DisplaySurface && p.prim_path.contains(key)),
            "missing bound DisplaySurface artwork key {key}"
        );
    }

    // Center aisle (`BL -10..+10 in`, `WL 129..194 in`, headroom >= 65 in) unobstructed FS 300..840.
    let cabin_prims: Vec<&Wp3dMeshPrim> = prims
        .iter()
        .filter(|p| p.prim_path.starts_with("/Wp3d/MissionCabin/"))
        .collect();
    for prim in &cabin_prims {
        for p in world_verts(prim) {
            let (fs, bl, wl) = (y_to_fs(p.y), x_to_bl(p.x), z_to_wl(p.z));
            let in_aisle = (302.0..=840.0).contains(&fs)
                && bl.abs() < 10.5
                && (CABIN_FLOOR_WL_IN + 3.0..=CABIN_FLOOR_WL_IN + 68.0).contains(&wl);
            assert!(
                !in_aisle,
                "{} intrudes into center walkway aisle at FS={fs:.1} BL={bl:.1} WL={wl:.1}",
                prim.prim_path
            );
        }
    }

    // Observer bubble dome sightlines from inside each of the 5 bubble stations outward!
    let skip_glass = |p: &Wp3dMeshPrim| p.role == Wp3dPartRole::CabinGlass;
    let bubbles: Vec<(f32, &crate::stations::WindowAperture)> = PORT_CABIN_WINDOWS
        .iter()
        .filter(|w| w.bubble_protrusion_in > 0.0)
        .map(|w| (-1.0_f32, w))
        .chain(
            STARBOARD_CABIN_WINDOWS
                .iter()
                .filter(|w| w.bubble_protrusion_in > 0.0)
                .map(|w| (1.0_f32, w)),
        )
        .collect();
    assert_eq!(bubbles.len(), 5, "expected 5 NOAA observer bubble domes");
    for (side, w) in bubbles {
        let eye = station_to_m(w.fs_in, side * 46.0, w.wl_in);
        let dir = Vec3::new(side, 0.0, 0.0);
        let hit = first_opaque_hit(&prims, eye, dir, 0.05, 1.2, skip_glass);
        assert!(
            hit.is_none(),
            "observer bubble {} outward sightline blocked by {:?}",
            w.id,
            hit
        );
    }
}

#[test]
fn zero_interior_vertices_protrude_outside_outer_fuselage_mould_line() {
    let interior: Vec<Wp3dMeshPrim> = wp3d_mesh_prims()
        .into_iter()
        .filter(|p| {
            matches!(
                p.role,
                Wp3dPartRole::CabinInterior
                    | Wp3dPartRole::CockpitControl
                    | Wp3dPartRole::DisplaySurface
                    | Wp3dPartRole::PilotFigure
            )
        })
        .collect();
    assert!(
        interior.len() >= 200,
        "expected >= 200 interior prims, got {}",
        interior.len()
    );
    assert_inside_skin(&interior);
}

#[test]
fn loose_prints_lie_clear_of_the_lid_or_board_behind_them() {
    let prims = wp3d_mesh_prims();
    for drawing in ["/laptop_chart/print", "/flight_level_log/print"] {
        let prints: Vec<_> = prims
            .iter()
            .filter(|p| p.prim_path.ends_with(drawing))
            .collect();
        assert!(!prints.is_empty(), "no {drawing} in the cabin");
        for print in prints {
            let itself = |p: &Wp3dMeshPrim| p.prim_path == print.prim_path;
            let corners = world_verts(print);
            for quad in corners.as_chunks::<4>().0 {
                let [a, b, _, d] = *quad;
                let out = (d - a).cross(b - a).normalize();
                let centre = quad.iter().sum::<Vec3>() / 4.0;
                for corner in *quad {
                    let at = corner.lerp(centre, 0.1);
                    let covered = first_opaque_hit(&prims, at, out, 1.0e-4, 0.01, itself);
                    assert!(covered.is_none(), "{drawing} is covered by {covered:?}");
                    // The lid reaches a little past its picture. A corner sunk behind the
                    // lining has the lining between it and the aisle.
                    let rim = corner.lerp(centre, -0.15);
                    let aisle = Vec3::new(-rim.x.signum(), 0.0, 0.0);
                    let sunk = first_opaque_hit(&prims, rim, aisle, 0.0, rim.x.abs(), |p| {
                        !p.prim_path.contains("/Liner/")
                    });
                    assert!(
                        sunk.is_none(),
                        "{} at FS={:.1} BL={:.1} WL={:.1} is behind {sunk:?}",
                        print.prim_path,
                        y_to_fs(rim.y),
                        x_to_bl(rim.x),
                        z_to_wl(rim.z)
                    );
                    let behind = first_opaque_hit(&prims, at, -out, 0.0, 0.01, itself);
                    assert!(
                        behind.as_ref().is_some_and(|(_, gap)| *gap > 4.0e-4),
                        "{drawing} floats, or flickers through its backing: {behind:?}"
                    );
                }
            }
        }
    }
}
