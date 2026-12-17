use glam::{DVec3, Vec3};

use super::{
    BEZEL_PROUD_M, DIAL_FRACTION, FACE_RECESS_M, GLASS_RECESS_M, instrument_panel_prims, openings,
    panel_frame,
};
use crate::mesh::plate::circle_inside;
use crate::{P38PartRole, p38g_cockpit_contract};

// TM 1-413 §9a distinguishes the painted face from the glass
// over each dial. The board needs a broad highlight in the wing pair.
#[test]
fn the_satin_board_and_cover_glass_have_different_finishes() {
    let parts = instrument_panel_prims();
    let finish = |name: &str| {
        parts
            .iter()
            .find(|p| p.prim_path.ends_with(name))
            .unwrap()
            .material
    };
    let board = finish("/InstrumentPanel/Board");
    let glazing = finish("/InstrumentPanel/CoverGlass");
    assert!((0.31..0.57).contains(&board.roughness));
    assert!(board.metallic < 0.1 && board.opacity == 1.);
    assert!(board.diffuse_rgb.iter().all(|x| (0.01..0.06).contains(x)));
    assert!(glazing.opacity < 0.2 && glazing.roughness < 0.16);
}

#[test]
fn every_layout_slot_gets_one_display_surface_sized_from_its_bezel() {
    let openings = openings();
    assert_eq!(openings.len(), 27);
    let prims = instrument_panel_prims();
    let faces: Vec<_> = prims
        .iter()
        .filter(|p| p.role == P38PartRole::DisplaySurface && p.prim_path.contains("/Instruments/"))
        .collect();
    assert_eq!(faces.len(), openings.len());
    for o in &openings {
        let path = format!(
            "/P38g/CockpitInterior/Instruments/{}/{}",
            o.slot, o.instrument
        );
        let face = faces.iter().find(|p| p.prim_path == path).expect(&path);
        let xs: Vec<f32> = face.vertices.iter().map(|v| v.position[0]).collect();
        let width = xs.iter().copied().fold(f32::MIN, f32::max)
            - xs.iter().copied().fold(f32::MAX, f32::min);
        assert!((width - o.dial_diameter_m).abs() < 1e-5);
        // The pack prints the face at the bezel bore's share of the case.
        assert!((o.dial_diameter_m - o.case_diameter_m * DIAL_FRACTION).abs() < 5e-4);
        // u runs right, v runs down the dial.
        let top_left = face.vertices.iter().find(|v| v.uv == [0.0, 0.0]).unwrap();
        let bottom_right = face.vertices.iter().find(|v| v.uv == [1.0, 1.0]).unwrap();
        assert!(top_left.position[0] < bottom_right.position[0]);
        assert!(top_left.position[2] > bottom_right.position[2]);
    }
}

#[test]
fn dial_faces_face_the_pilot_recessed_behind_bezel_and_glass() {
    const {
        assert!(GLASS_RECESS_M < FACE_RECESS_M);
        assert!(FACE_RECESS_M >= 0.008 && FACE_RECESS_M <= 0.010);
        assert!(
            BEZEL_PROUD_M > GLASS_RECESS_M,
            "glass sits inside the bezel"
        );
    }
    let eye = DVec3::from_array(p38g_cockpit_contract().design_eyepoint_m.map(f64::from));
    for prim in instrument_panel_prims()
        .iter()
        .filter(|p| p.role == P38PartRole::DisplaySurface)
    {
        let at = |i: usize| {
            let p = Vec3::from_array(prim.vertices[i].position).as_dvec3();
            prim.rest_to_aircraft.transform_point3(p)
        };
        let [a, b, c] = [0, 1, 2].map(|k| at(prim.indices[k] as usize));
        let normal = (b - a).cross(c - a).normalize();
        assert!(
            normal.dot((eye - a).normalize()) > 0.5,
            "{}",
            prim.prim_path
        );
    }
}

#[test]
fn every_case_sits_inside_the_measured_board_and_clear_of_its_neighbours() {
    let outline = p38g_cockpit_contract().main_instrument_panel_outline_m;
    let openings = openings();
    for lamp in super::cases::WARNING_LAMPS {
        let r = 0.5 * lamp.diameter_m;
        assert!(
            circle_inside(outline, lamp.centre, r + super::FLANGE_M),
            "{}",
            lamp.name
        );
        for o in &openings {
            let [x, z] = o.centre;
            let gap = (x - lamp.centre[0]).hypot(z - lamp.centre[1]) - r - 0.5 * o.case_diameter_m;
            assert!(gap > 0.0002, "{} and {} overlap", lamp.name, o.slot);
        }
    }
    for (i, o) in openings.iter().enumerate() {
        let t = 0.5 * o.case_diameter_m + super::FLANGE_M;
        let [x, z] = o.centre;
        assert!(
            circle_inside(outline, o.centre, t),
            "{} leaves the board",
            o.slot
        );
        for other in openings.iter().skip(i + 1) {
            let [ox, oz] = other.centre;
            let r = 0.5 * o.case_diameter_m;
            let gap =
                (ox - x).hypot(oz - z) - r - 0.5 * other.case_diameter_m - 2. * super::FLANGE_M;
            assert!(gap > 0.0002, "{} and {} overlap", o.slot, other.slot);
        }
    }
}

/// The highest point of the board's crown, aircraft frame.
fn crown_top_m() -> DVec3 {
    let outline = p38g_cockpit_contract().main_instrument_panel_outline_m;
    let top = outline.iter().max_by(|a, b| a[1].total_cmp(&b[1])).unwrap();
    panel_frame().transform_point3(DVec3::new(f64::from(top[0]), 0.0, f64::from(top[1])))
}

#[test]
fn the_crown_clears_the_gunsight_mount_and_the_board_fits_the_gondola() {
    let contract = p38g_cockpit_contract();
    let crown = crown_top_m();
    let sight = &contract.reflector_gunsight_mount;
    // The mount is a plate tilted back about its centre; its lowest edge.
    let [_, sy, sz] = sight.center_m.map(f64::from);
    let half = 0.5 * f64::from(sight.height_m);
    let tilt = f64::from(sight.tilt_deg).to_radians();
    let sight_bottom = DVec3::new(0.0, sy + half * tilt.sin(), sz - half * tilt.cos());
    assert!(
        crown.z < sight_bottom.z || (crown.y - sight_bottom.y).abs() > 0.02,
        "crown {crown} meets the gunsight mount's lower edge {sight_bottom}"
    );
    // Every outline corner lies inside the gondola's cross-section at its
    // station, below the hull top the windscreen frame sits on.
    for &[x, z] in contract.main_instrument_panel_outline_m {
        let p = panel_frame().transform_point3(DVec3::new(f64::from(x), 0.0, f64::from(z)));
        let (z_mid, half_w, z_top, z_bot, _, _) = crate::interpolate_gondola(p.y as f32);
        assert!(
            (p.x.abs() as f32) < half_w,
            "corner {x},{z} at {p} beyond the {half_w} m half-width"
        );
        assert!(
            (p.z as f32) < z_top + 0.25 && (p.z as f32) > z_bot,
            "corner {x},{z} at {p} outside {z_bot}..{z_top} (mid {z_mid})"
        );
    }
}

#[test]
fn fixed_marks_stay_between_each_unpowered_face_and_its_cover() {
    let parts = instrument_panel_prims();
    let mut points = Vec::new();
    for piece in ["/CaseMarkings", "/Spindles/AirTemperatureHand"] {
        let markings = parts.iter().find(|p| p.prim_path.ends_with(piece)).unwrap();
        assert!(!markings.vertices.is_empty());
        assert_eq!(markings.rest_to_aircraft, panel_frame());
        points.extend(markings.vertices.iter().map(|v| Vec3::from(v.position)));
    }
    for opening in openings()
        .iter()
        .filter(|o| o.instrument == super::EMPTY_INSTRUMENT && o.slot != super::position::SLOT)
    {
        let centre = opening.at(BEZEL_PROUD_M - FACE_RECESS_M);
        let before = points.len();
        points.retain(|p| {
            let offset = *p - centre;
            if offset.x.hypot(offset.z) > opening.dial_radius() {
                return true;
            }
            assert!(offset.y <= 0.0 && offset.y > GLASS_RECESS_M - FACE_RECESS_M);
            false
        });
        assert!(points.len() < before, "{}", opening.slot);
    }
    assert!(points.is_empty());
}

#[test]
fn both_plate_faces_cover_only_the_stock_between_the_bores() {
    let parts = instrument_panel_prims();
    let panel = parts
        .iter()
        .find(|p| p.prim_path.ends_with("/Board"))
        .unwrap();
    let mut area = [0.0_f64; 2];
    for triangle in panel.indices.as_chunks::<3>().0 {
        let [a, b, c] = triangle.map(|i| &panel.vertices[i as usize]);
        if a.position[1] == b.position[1] && b.position[1] == c.position[1] {
            let y = a.position[1];
            let (sign, expected) = if y < -0.005 {
                (-1., -0.006)
            } else {
                (1., -0.006 + 0.003175)
            };
            assert!((y - expected).abs() < 1e-7);
            assert!([a, b, c].iter().all(|v| v.normal[1] * sign > 0.999));
            let [u, v, w] = [a, b, c].map(|p| DVec3::from(p.position.map(f64::from)));
            area[usize::from(sign > 0.)] += 0.5 * (v - u).cross(w - u).y * f64::from(sign);
        }
    }
    let rim = super::binding::contour();
    let stock: f64 = rim
        .iter()
        .zip(rim.iter().cycle().skip(1))
        .map(|(&[x, z], &[u, v])| 0.5 * f64::from(z * u - x * v))
        .sum();
    // The compass feet bear on solid stock. The opening lies in its bracket.
    let radii = openings()
        .into_iter()
        .filter(|o| o.slot != "magnetic_compass")
        .map(|o| o.hole_radius())
        .chain(
            super::cases::WARNING_LAMPS
                .into_iter()
                .map(|l| l.diameter_m * 0.5),
        );
    let removed: f64 = radii
        .map(|r| f64::from(r).powi(2) * 32. * (std::f64::consts::TAU / 64.).sin())
        .sum();
    for a in area {
        assert!(
            (a - (stock - removed)).abs() < 2.0e-6,
            "stock {stock}, removed {removed}, area {a}"
        );
    }
}

#[test]
fn switch_box_clears_the_bottom_bezels() {
    let parts = crate::cockpit_fittings::fitting_prims();
    // The inclined upper face overlaps the board in elevation but
    // stays aft of the lower bezels. Test the full forward extent of
    // the switch assembly, including the return lugs, against that rake.
    let enclosure = parts
        .iter()
        .filter(|p| p.prim_path.starts_with("/P38g/CockpitInterior/SwitchBoxes"))
        .flat_map(|p| p.vertices.iter().map(|v| Vec3::from(v.position)))
        .collect::<Vec<_>>();
    assert!(!enclosure.is_empty());
    for case in openings() {
        let lowest = case.at(BEZEL_PROUD_M) - Vec3::Z * (case.hole_radius() + super::FLANGE_M);
        let limit = panel_frame().transform_point3(lowest.as_dvec3()).as_vec3();
        for pt in &enclosure {
            assert!(
                pt.z < limit.z - 0.002 || pt.y < limit.y - 0.009,
                "{} switch at {pt} approaching bezel {limit}",
                case.slot
            );
        }
    }
}

#[test]
fn position_windows_uncover_only_their_own_discs() {
    let parts = instrument_panel_prims();
    let plate = parts
        .iter()
        .find(|p| p.prim_path.ends_with("/flap_and_gear_position/empty"))
        .unwrap();
    let returns = parts
        .iter()
        .find(|p| p.prim_path.ends_with("/Position/Returns"))
        .unwrap();
    let discs: Vec<_> = parts
        .iter()
        .filter(|p| p.prim_path.ends_with("/rotor"))
        .collect();
    assert_eq!(discs.len(), 4);
    let points = |p: &crate::P38MeshPrim| {
        p.vertices
            .iter()
            .map(|v| Vec3::from(v.position))
            .collect::<Vec<_>>()
    };
    let back = points(returns).iter().map(|p| p.y).fold(f32::MIN, f32::max);
    let mask = points(plate);
    let mut counts = [0_usize; 4];
    for &[i, j, k] in plate.indices.as_chunks::<3>().0 {
        let [a, b, c] = [i, j, k].map(|n| mask[n as usize]);
        assert!((b - a).cross(c - a).dot(Vec3::NEG_Y) > 0.);
    }
    for hole in mask.iter().skip(4) {
        let mut found = false;
        for (i, disc) in discs.iter().enumerate() {
            let pivot = Vec3::from(disc.control_joints[0].origin_m);
            assert!(pivot.y > back && pivot.y - back < 0.001);
            let r = points(disc)
                .iter()
                .map(|p| p.distance(pivot))
                .fold(0., f32::max);
            if hole.distance(pivot) < r {
                assert!(!found);
                counts[i] = counts[i].wrapping_add(1);
                found = true;
            }
        }
        assert!(found, "unbacked edge {hole:?}");
    }
    assert!(counts.into_iter().all(|n| n >= 32));
}

#[test]
fn the_flat_crystals_have_two_interfaces_with_room_for_the_tach_caps() {
    let parts = instrument_panel_prims();
    let vertices = |name: &str| {
        parts
            .iter()
            .find(|p| p.prim_path.ends_with(name))
            .unwrap()
            .vertices
            .iter()
            .map(|v| Vec3::from(v.position))
    };
    let crystals = vertices("/InstrumentPanel/CoverGlass");
    for o in openings().iter().filter(|o| o.slot != super::compass::SLOT) {
        let base = o.at(0.);
        let radius = o.dial_radius();
        let inside = |p: &Vec3| {
            let offset = *p - base;
            offset.x.hypot(offset.z) < radius + 0.0005
        };
        let mut low = f32::INFINITY;
        let mut high = f32::NEG_INFINITY;
        for p in crystals.clone().filter(inside) {
            let depth = base.y - p.y;
            low = low.min(depth);
            high = high.max(depth);
        }
        assert!(
            low > 0. && high < BEZEL_PROUD_M && high - low > 0.001,
            "{}",
            o.slot
        );
        for name in [
            "/Spindles/Caps",
            "/InstrumentPanel/Slots",
            "/Horizon/Housing",
        ] {
            for p in vertices(name).filter(inside) {
                assert!(
                    base.y - p.y < low - 0.0003 || base.y - p.y > high + 0.0003,
                    "{} {name} {p}",
                    o.slot
                );
            }
        }
    }
}
