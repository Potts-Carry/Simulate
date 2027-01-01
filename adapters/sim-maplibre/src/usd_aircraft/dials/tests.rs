mod inclinometer;
mod plates;
mod pressure;
mod screens;
mod spindles;

use glam::{DVec3, Vec2, Vec3};
use sim_core::{AirframeArticulation, InstrumentNeedles};

use super::atlas::AtlasBuilder;
use super::needle::ear_clip;
use super::{FACE_PX, face_geometry};
use crate::{PartRole, PartSurface, SlotCameraRole, UsdAircraftAsset, UsdMeshPart};

fn area([a, b, c]: [Vec2; 3]) -> f32 {
    0.5 * (b - a).perp_dot(c - a)
}

#[test]
fn ear_clipping_covers_a_concave_pointer_exactly() {
    // The altimeter's ten-thousands pointer: a triangle on a thin shaft.
    let outline = [
        Vec2::new(0.0, 10.0),
        Vec2::new(2.0, 8.0),
        Vec2::new(0.3, 8.0),
        Vec2::new(0.3, 0.0),
        Vec2::new(-0.3, 0.0),
        Vec2::new(-0.3, 8.0),
        Vec2::new(-2.0, 8.0),
    ];
    let triangles = ear_clip(&outline);
    assert_eq!(triangles.len(), outline.len() - 2);
    let total: f32 = triangles.iter().map(|&t| area(t)).sum();
    // Shaft 0.6 x 8 plus a triangle 4 wide and 2 tall.
    assert!((total - (0.6 * 8.0 + 4.0)).abs() < 1e-4, "{total}");
    assert!(triangles.iter().all(|&t| area(t) > 0.0));
}

#[test]
fn the_atlas_carries_a_full_mip_chain() {
    let mut builder = AtlasBuilder::new(5, 8);
    let rect = builder.place(4, [8, 8], &[255; 8 * 8 * 4]);
    assert_eq!(rect, [0.0, 0.5, 0.25, 0.5]);
    let atlas = builder.finish();
    assert_eq!(atlas.size(), (32, 16));
    let levels = atlas.levels();
    assert_eq!(levels.len(), 6);
    assert_eq!(levels.last().unwrap().len(), 4);
}

fn p38() -> UsdAircraftAsset {
    UsdAircraftAsset::p38g().unwrap()
}

fn needles(asset: &UsdAircraftAsset) -> Vec<(usize, &UsdMeshPart)> {
    asset
        .parts()
        .iter()
        .enumerate()
        .filter(|(_, p)| p.role == PartRole::InstrumentNeedle)
        .collect()
}

#[test]
fn every_p38_face_prints_its_dial_and_carries_its_needles() {
    let asset = p38();
    assert!(asset.display_atlas().is_some());
    let faces: Vec<&UsdMeshPart> = asset
        .parts()
        .iter()
        .filter(|p| p.role == PartRole::DisplaySurface && p.prim_path.contains("/Instruments/"))
        .collect();
    // Sixteen pack dials, six of Indicate's own and five fixed faces.
    assert_eq!(faces.len(), 27);
    let printed: Vec<_> = faces
        .iter()
        .filter(|f| !f.prim_path.ends_with("/empty"))
        .collect();
    assert_eq!(printed.len(), 22);
    let (atlas_px, _) = asset.display_atlas().unwrap().size();
    let pack = sim_p38g::p38g_instrument_pack().unwrap();
    for face in printed {
        let PartSurface::Display { uv_rect, glow_rgb } = face.surface else {
            panic!("{} is not printed", face.prim_path);
        };
        assert!(uv_rect[2] > 0.0 && uv_rect[3] > 0.0);
        assert!(glow_rgb.iter().any(|c| *c > 0.1), "radium paint glows");
        // The quad spans the printed face: its share of the bake's cell is
        // the face's share of the case.
        let (_, radius_m) = face_geometry(face).unwrap();
        let cell = FACE_PX as f32 / atlas_px as f32;
        let share = uv_rect[2] / cell;
        let case_m = radius_m / share * 2.0;
        let key = face.prim_path.rsplit('/').next().unwrap();
        let case = pack.instrument(key).unwrap().bezel.diameter_m() as f32;
        assert!(
            (case_m - case).abs() < 2e-4,
            "{} case {case_m}",
            face.prim_path
        );
    }
    // One needle per single-pointer dial, three on the altimeter, each
    // engine gage unit and the clock, two on each fuel gauge and on the
    // turn and bank (its needle and ball), one bank index on the horizon,
    // a synchroscope and an inclinometer inside the directional gyro.
    let needles: Vec<_> = needles(&asset)
        .into_iter()
        .filter(|(_, p)| !p.prim_path.ends_with("/Carrier"))
        .collect();
    assert_eq!(needles.len(), 11 + 3 + 2 * 3 + 2 * 2 + 3 + 2 + 1 + 1 + 1);
    let altimeter: Vec<_> = needles
        .iter()
        .filter(|(_, p)| p.prim_path.contains("/flight_altimeter/altimeter/"))
        .map(|(_, p)| p.needle_channel)
        .collect();
    let expected: Vec<_> = (0..3)
        .map(|hand| InstrumentNeedles::channel(1, hand))
        .collect();
    assert_eq!(altimeter, expected);
    assert_eq!(FACE_PX % 4, 0);
}

#[test]
fn p38_needles_stand_between_face_and_glass_and_turn_clockwise_from_the_seat() {
    let asset = p38();
    let (index, needle) = needles(&asset)
        .into_iter()
        .find(|(_, p)| p.prim_path.ends_with("/flight_airspeed/airspeed/Pointer0"))
        .unwrap();
    let face = asset
        .parts()
        .iter()
        .find(|p| p.prim_path == "/P38g/CockpitInterior/Instruments/flight_airspeed/airspeed")
        .unwrap();
    let (centre, _) = face_geometry(face).unwrap();
    let face_at = face.rest_to_aircraft.transform_point3(centre.as_dvec3());
    let pivot = needle.rest_to_aircraft.transform_point3(DVec3::ZERO);
    let out_of_face = face.rest_to_aircraft.transform_vector3(DVec3::NEG_Y);
    let standoff = (pivot - face_at).dot(out_of_face);
    assert!(
        standoff > 0.001 && standoff < 0.003,
        "{standoff} m off the face"
    );

    let tip_at = |angle: f64| {
        let mut art = AirframeArticulation::default();
        art.instrument_needles.set(0, 0, angle);
        let draws = asset.evaluate_draws(&art, SlotCameraRole::PilotEye);
        let draw = draws.iter().find(|d| d.part_index == index).unwrap();
        draw.part_to_aircraft.transform_vector3(DVec3::Z)
    };
    let (rest, quarter) = (tip_at(0.0), tip_at(std::f64::consts::FRAC_PI_2));
    assert!(rest.dot(quarter).abs() < 1e-6, "{rest} {quarter}");
    // Seen from the seat, looking into the panel, a positive angle turns
    // the needle clockwise.
    let into_panel = face.rest_to_aircraft.transform_vector3(DVec3::Y);
    assert!(
        rest.cross(quarter).dot(into_panel) > 0.9,
        "{rest} {quarter}"
    );

    let mut hidden = AirframeArticulation::default();
    hidden.instrument_needles.set_visible(0, 0, false);
    let draws = asset.evaluate_draws(&hidden, SlotCameraRole::PilotEye);
    assert!(draws.iter().all(|d| d.part_index != index));
}

#[test]
fn the_kollsman_drum_turns_its_next_digit_into_the_window() {
    let asset = pressure::separate_wheels();
    let face = asset
        .parts()
        .iter()
        .find(|p| p.prim_path == "/P38g/CockpitInterior/Instruments/flight_altimeter/altimeter")
        .unwrap();
    // The face is a square frame round the window: four quads.
    assert_eq!(face.indices.len(), 4 * 6);
    let toward_pilot = face.rest_to_aircraft.transform_vector3(DVec3::NEG_Y);
    let drums: Vec<(usize, &UsdMeshPart)> = asset
        .parts()
        .iter()
        .enumerate()
        .filter(|(_, p)| p.role == PartRole::InstrumentDrum && p.prim_path.contains("/Drum"))
        .collect();
    assert_eq!(drums.len(), 4, "29.92 on four wheels");
    assert!(
        asset
            .parts()
            .iter()
            .any(|p| p.prim_path.ends_with("/DrumSeparator"))
    );
    let (index, wheel) = drums[0];
    // The rim's outward normal at digit 1's centre, v = 0.15.
    let digit_one = wheel
        .vertices
        .iter()
        .min_by(|a, b| (a.uv[1] - 0.15).abs().total_cmp(&(b.uv[1] - 0.15).abs()))
        .unwrap();
    let normal_at = |position: f64| {
        let mut art = AirframeArticulation::default();
        art.instrument_needles.set_wheel(1, 0, position);
        let draws = asset.evaluate_draws(&art, SlotCameraRole::PilotEye);
        let draw = draws.iter().find(|d| d.part_index == index).unwrap();
        draw.part_to_aircraft
            .transform_vector3(Vec3::from_array(digit_one.normal).as_dvec3())
            .normalize()
    };
    assert!(
        normal_at(0.0).dot(toward_pilot) < 0.85,
        "digit 1 is off centre at rest"
    );
    assert!(
        normal_at(1.0).dot(toward_pilot) > 0.99,
        "digit 1 faces the pilot at 1"
    );
    // A drum with no value is not drawn.
    let mut blank = AirframeArticulation::default();
    blank.instrument_needles.set_slot_state(1, false, false);
    let draws = asset.evaluate_draws(&blank, SlotCameraRole::PilotEye);
    assert!(draws.iter().all(|d| d.part_index != index));
}

#[test]
fn every_dial_has_a_failure_flag_that_shows_only_when_flagged() {
    let asset = p38();
    let flags: Vec<(usize, &UsdMeshPart)> = asset
        .parts()
        .iter()
        .enumerate()
        .filter(|(_, p)| p.role == PartRole::InstrumentFlag)
        .collect();
    assert_eq!(flags.len(), 22);
    let shown = |art: &AirframeArticulation| {
        let draws = asset.evaluate_draws(art, SlotCameraRole::PilotEye);
        flags
            .iter()
            .filter(|(i, _)| draws.iter().any(|d| d.part_index == *i))
            .count()
    };
    assert_eq!(shown(&AirframeArticulation::default()), 0);
    let mut art = AirframeArticulation::default();
    art.instrument_needles.set_slot_state(0, true, true);
    assert_eq!(shown(&art), 1);
}

/// The gyro horizon's bar is a card that turns and slides on its card
/// channel; the directional gyro's and compass's heading cards are drums
/// turning on their slots' first wheel channel; the miniature aircraft, the
/// lubber lines and the turn indicator's tube are fixed in front.
#[test]
fn cards_tapes_and_overlays_stand_in_front_of_their_faces() {
    let asset = p38();
    let card = |path: &str| {
        asset
            .parts()
            .iter()
            .enumerate()
            .find(|(_, p)| p.prim_path.contains(path))
            .unwrap()
    };
    let (bar_index, bar) = card("/gyro_horizon/gyro_horizon/Card0/0");
    let (_, rim) = card("/gyro_horizon/gyro_horizon/Card0/1");
    assert_eq!(rim.needle_channel, bar.needle_channel);
    assert!(matches!(bar.surface, PartSurface::Luminous { .. }));
    assert!(matches!(rim.surface, PartSurface::Material));
    let (_, miniature) = card("/gyro_horizon/gyro_horizon/Overlay1/0");
    assert!(matches!(miniature.surface, PartSurface::Luminous { .. }));
    assert_eq!(bar.role, PartRole::InstrumentCard);
    let channel = bar.needle_channel.unwrap();
    let (slot, _) = (
        channel / sim_core::CARDS_PER_SLOT,
        channel % sim_core::CARDS_PER_SLOT,
    );
    let tip = Vec3::from_array(
        bar.vertices
            .iter()
            .max_by(|a, b| a.position[0].total_cmp(&b.position[0]))
            .unwrap()
            .position,
    )
    .as_dvec3();
    let at = |turn: f64, travel: f64| {
        let mut art = AirframeArticulation::default();
        art.instrument_needles.set_card(slot, 0, turn, travel, true);
        let draws = asset.evaluate_draws(&art, SlotCameraRole::PilotEye);
        let draw = draws.iter().find(|d| d.part_index == bar_index).unwrap();
        draw.part_to_aircraft.transform_point3(tip)
    };
    let level = at(0.0, 0.0);
    // Turned clockwise as the pilot sees it, the bar's right end drops.
    assert!(at(0.3, 0.0).z < level.z - 0.003);
    // Travelling down the card lowers it.
    assert!(at(0.0, 0.005).z < level.z - 0.004);
    for path in [
        "/directional_gyro/directional_gyro/Tape",
        "/magnetic_compass/magnetic_compass/Tape",
    ] {
        let (_, tape) = card(path);
        assert_eq!(tape.role, PartRole::InstrumentDrum);
        assert!(matches!(tape.surface, PartSurface::Display { .. }));
        assert_eq!(
            tape.needle_channel
                .map(|c| c % sim_core::DRUM_WHEELS_PER_SLOT),
            Some(0)
        );
    }
    for path in [
        "/gyro_horizon/gyro_horizon/Overlay0/",
        "/turn_and_bank/turn_and_bank/Overlay0/",
    ] {
        assert_eq!(card(path).1.role, PartRole::CabinInterior);
    }
}

/// Every placard whose wording the photographs show is printed on its plate.
#[test]
fn sourced_placards_are_lettered_on_their_plates() {
    let asset = p38();
    let atlas = asset.display_atlas().unwrap();
    let (w, h) = atlas.size();
    let pixels = atlas.levels().first().unwrap();
    let mut used = std::collections::BTreeSet::new();
    let plates = sim_p38g::p38g_placards();
    for label in plates {
        let path = format!("/P38g/CockpitInterior/Placards/{}", label.name);
        let plate = asset.parts().iter().find(|p| p.prim_path == path).unwrap();
        let PartSurface::Display {
            uv_rect: [u, v, du, dv],
            glow_rgb,
        } = plate.surface
        else {
            panic!("{} is not lettered", plate.prim_path);
        };
        assert_eq!(glow_rgb, [0.; 3]);
        let [x, y, dx, dy] =
            [u * w as f32, v * h as f32, du * w as f32, dv * h as f32].map(|s| s.round() as usize);
        let ratio = Vec3::from(label.right_m).length() / Vec3::from(label.up_m).length();
        let difference = (ratio * dy as f32 - dx as f32).abs();
        assert!(
            difference <= 0.55 * ratio.max(1.),
            "{path} {dx}x{dy} distorts {ratio}"
        );
        assert!(x + dx <= w as usize && y + dy <= h as usize, "{path}");
        let dark_ink = matches!(label.name, "Lights" | "PortLights" | "PortWalkLimit");
        let corner = 4 * (w as usize * y + x);
        if label.stencil_ink_srgb().is_some() {
            assert_eq!(
                &pixels[corner..corner + 3],
                &plate.material.diffuse_rgb.map(super::atlas::to_srgb_byte)
            );
        } else {
            assert!(pixels[corner] < 40, "expected dark ground on {path}");
        }
        let count = label.text.lines().count();
        let mut lines = vec![0; count];
        for r in 0..dy {
            for c in 0..dx {
                let pixel = (r + y) * w as usize + c + x;
                assert!(used.insert(pixel), "overprinted {path}");
                assert_eq!(pixels[4 * pixel + 3], 0);
                let ink = if dark_ink {
                    pixels[4 * pixel] < 65
                } else {
                    pixels[4 * pixel] > 135
                };
                if ink {
                    assert!(c > 0 && c + 1 < dx && r > 0 && r + 1 < dy, "clipped {path}");
                    let line = &mut lines[(r * count) / dy];
                    *line = usize::wrapping_add(*line, 1);
                }
            }
        }
        assert!(
            lines.iter().all(|&n| n > 8),
            "missing line on {path} {lines:?}"
        );
    }
}

#[test]
fn unbound_cases_carry_fixed_ink_without_light_or_live_needles() {
    let asset = p38();
    let atlas = asset.display_atlas().unwrap();
    let (w, h) = atlas.size();
    assert!(w <= 8192 && h <= 8192);
    let pixels = atlas.levels().first().unwrap();
    let mut names = Vec::new();
    for part in asset
        .parts()
        .iter()
        .filter(|p| p.prim_path.ends_with("/empty"))
    {
        let PartSurface::Display {
            uv_rect: [u, v, du, dv],
            glow_rgb,
        } = part.surface
        else {
            panic!("unprinted fixed face {}", part.prim_path);
        };
        assert_eq!(glow_rgb, [0.; 3]);
        let slot = part.prim_path.strip_suffix("/empty").unwrap();
        assert!(
            !asset
                .parts()
                .iter()
                .any(|p| p.prim_path.starts_with(slot) && p.needle_channel.is_some())
        );
        let bounds = |a: f32, d: f32, n: u32| {
            (a * n as f32).round() as usize..((a + d) * n as f32).round() as usize
        };
        let mut ink = 0;
        let mut paper = 0;
        let mut amber = 0;
        for y in bounds(v, dv, h) {
            for x in bounds(u, du, w) {
                let i = (y * w as usize + x) * 4;
                assert_eq!(pixels[i + 3], 0);
                ink += usize::from(pixels[i] > 160);
                paper += usize::from(pixels[i] < 32);
                amber += usize::from(pixels[i] > 165 && pixels[i + 1] < 145 && pixels[i + 2] < 93);
            }
        }
        assert!(ink > 1500 && paper > ink, "{slot} has {ink} bright pixels");
        if slot.ends_with("/oxygen_pressure") {
            assert!(amber > 850, "missing low arc, only {amber} amber pixels");
        }
        names.push(slot);
    }
    assert_eq!(
        names.iter().filter(|k| k.contains("/Instruments/")).count(),
        5
    );
    assert!(names.iter().any(|k| k.ends_with("/Oxygen/oxygen_pressure")));
    assert_eq!(names.len(), 6);
}

#[test]
fn each_separate_spindle_has_a_cap_proud_of_all_its_own_hands() {
    let asset = p38();
    for (slot, expected) in [
        ("engine_gage_left", 3),
        ("engine_gage_right", 3),
        ("flight_altimeter", 1),
        ("fuel_front", 1),
        ("fuel_rear", 1),
    ] {
        let prefix = format!("/P38g/CockpitInterior/Instruments/{slot}/");
        let group: Vec<_> = asset
            .parts()
            .iter()
            .filter(|p| p.prim_path.starts_with(&prefix))
            .collect();
        let hubs: Vec<_> = group
            .iter()
            .filter(|p| p.prim_path.contains("/Hub"))
            .collect();
        assert_eq!(hubs.len(), expected, "{slot}");
        for hub in hubs {
            let local = hub.rest_to_aircraft.inverse();
            let height = hub
                .vertices
                .iter()
                .map(|v| -v.position[1])
                .fold(0., f32::max);
            let mut stacked = 0_usize;
            for hand in group
                .iter()
                .filter(|p| p.role == PartRole::InstrumentNeedle)
            {
                let frame = local * hand.rest_to_aircraft;
                let pivot = frame.transform_point3(DVec3::ZERO);
                if pivot.x.hypot(pivot.z) > 1e-6 {
                    continue;
                }
                stacked = stacked.wrapping_add(1);
                let top = hand
                    .vertices
                    .iter()
                    .map(|v| {
                        -frame
                            .transform_point3(DVec3::from(v.position.map(f64::from)))
                            .y
                    })
                    .fold(0.0, f64::max);
                assert!(
                    top < f64::from(height) && height < 0.006,
                    "{slot} {height} vs {top}"
                );
            }
            assert!(stacked > 0, "{slot} orphan cap");
        }
    }
}
