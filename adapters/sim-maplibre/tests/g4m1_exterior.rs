//! What the renderer draws of the built-in G4M1 as its flight model moves: the propellers at
//! any speed, the main gear from down to up, and the hands of the live instruments.

use std::error::Error;

use glam::{DMat4, DVec3, Vec3};
use sim_core::{
    AirframeArticulation, Block, ControlInputs, EngineStartMode, JSBSIM_DEFAULT_PERIOD,
    JsbsimFdmBlock, JsbsimFdmConfig, KinematicInput, SystemControls,
};
use sim_geo::Geodetic;
use sim_maplibre::{PartRole, SlotCameraRole, UsdAircraftAsset, UsdMeshPart};
use sim_pack::{LoadedSyspack, builtin_g4m1_package};

type Checked = Result<(), Box<dyn Error>>;

fn exterior(package: &LoadedSyspack) -> Result<UsdAircraftAsset, Box<dyn Error>> {
    Ok(UsdAircraftAsset::from_syspack_livery(package, "k-324")?)
}

fn lowest_z(part: &UsdMeshPart, to_aircraft: DMat4) -> f32 {
    let to_aircraft = to_aircraft.as_mat4();
    part.vertices
        .iter()
        .map(|v| to_aircraft.transform_point3(Vec3::from(v.position)).z)
        .fold(f32::INFINITY, f32::min)
}

/// Lowest point of the drawn parts whose path contains `name`.
fn lowest(asset: &UsdAircraftAsset, state: &AirframeArticulation, name: &str) -> f32 {
    asset
        .evaluate_draws(state, SlotCameraRole::External)
        .iter()
        .filter_map(|draw| Some((asset.parts().get(draw.part_index)?, draw)))
        .filter(|(part, _)| part.prim_path.contains(name))
        .map(|(part, draw)| lowest_z(part, draw.part_to_aircraft))
        .fold(f32::INFINITY, f32::min)
}

/// Solid blades or their blur are drawn on both sides, stopped, idling and at power.
#[test]
fn both_propellers_are_drawn_at_every_speed() -> Checked {
    let asset = exterior(&builtin_g4m1_package()?)?;
    for (rpm, role) in [
        (0.0, PartRole::PropellerBlades),
        (200.0, PartRole::PropellerBlades),
        (500.0, PartRole::PropellerDisc),
        (1_250.0, PartRole::PropellerDisc),
    ] {
        let mut state = AirframeArticulation {
            propeller_rpm: rpm,
            ..AirframeArticulation::default()
        };
        state.propeller_right.rpm = rpm;
        let draws = asset.evaluate_draws(&state, SlotCameraRole::External);
        for side in ["/PropLeft/", "/PropRight/"] {
            let drawn = draws
                .iter()
                .filter_map(|d| asset.parts().get(d.part_index))
                .filter(|p| p.role == role && p.prim_path.contains(side))
                .count();
            assert_eq!(drawn, 1, "{side} at {rpm} rpm");
        }
    }
    Ok(())
}

/// Both engines turn clockwise seen from the cockpit, so the solid blade that points to
/// starboard goes down as the shaft phase grows.
#[test]
fn both_propellers_turn_clockwise_from_the_cockpit() -> Checked {
    const STEP_RAD: f64 = 0.2;
    let asset = exterior(&builtin_g4m1_package()?)?;
    let pose = |phase_rad: f64, side: &str| {
        let mut state = AirframeArticulation {
            propeller_rpm: 200.0,
            propeller_sense: 1.0,
            propeller_phase_rad: phase_rad,
            ..AirframeArticulation::default()
        };
        state.propeller_right.rpm = 200.0;
        state.propeller_right.sense = 1.0;
        state.propeller_right.phase_rad = phase_rad;
        asset
            .evaluate_draws(&state, SlotCameraRole::External)
            .iter()
            .filter_map(|draw| Some((asset.parts().get(draw.part_index)?, draw)))
            .find(|(p, _)| p.role == PartRole::PropellerBlades && p.prim_path.contains(side))
            .map(|(_, draw)| draw.part_to_aircraft)
    };
    for side in ["/PropLeft/", "/PropRight/"] {
        let before = pose(0.0, side).ok_or("no blades")?;
        let after = pose(STEP_RAD, side).ok_or("no blades")?;
        let starboard = (after * before.inverse()).transform_vector3(DVec3::X);
        let turned = (-starboard.z).atan2(starboard.x);
        assert!((turned - STEP_RAD).abs() < 1e-3, "{side} turned {turned}");
    }
    Ok(())
}

/// The blade that stands up is as wide as the outline measured on the photographs, from the
/// first radius where the edges are readable to the last.
#[test]
fn the_blades_follow_the_measured_outline() -> Checked {
    const RADIUS_M: f32 = 1.702;
    let asset = exterior(&builtin_g4m1_package()?)?;
    let blades: Vec<_> = asset
        .parts()
        .iter()
        .filter(|p| p.role == PartRole::PropellerBlades)
        .collect();
    assert_eq!(blades.len(), 2);
    for part in blades {
        let at = || part.vertices.iter().map(|v| Vec3::from(v.position));
        let tip = at().map(|v| v.z).fold(f32::NEG_INFINITY, f32::max);
        for (share, measured_mm) in [(0.32, 209.0), (0.58, 267.0), (0.75, 240.0), (0.88, 193.0)] {
            let height = tip - (1.0 - share) * RADIUS_M;
            let section: Vec<Vec3> = at().filter(|v| (v.z - height).abs() < 0.015).collect();
            let width_mm = section
                .iter()
                .flat_map(|a| section.iter().map(|b| (*a - *b).truncate().length()))
                .fold(0.0, f32::max)
                * 1_000.0;
            assert!(
                (width_mm - measured_mm).abs() < 6.0,
                "{} at {share} R: {width_mm} against {measured_mm} mm",
                part.prim_path
            );
        }
    }
    Ok(())
}

/// The blur's texture coordinates reach from the hub to the blade tips and no farther.
#[test]
fn the_blur_covers_the_unit_disc_about_the_hub() -> Checked {
    let asset = exterior(&builtin_g4m1_package()?)?;
    let discs: Vec<_> = asset
        .parts()
        .iter()
        .filter(|p| p.role == PartRole::PropellerDisc)
        .collect();
    assert_eq!(discs.len(), 2);
    for disc in discs {
        let reach = disc
            .vertices
            .iter()
            .map(|v| v.uv.into_iter().map(|c| c * c).sum::<f32>().sqrt())
            .fold(0.0, f32::max);
        assert!((reach - 1.0).abs() < 1e-3, "{}: {reach}", disc.prim_path);
    }
    Ok(())
}

/// Selecting the gear up moves both wheels from under the nacelles into them, and the doors
/// close to the nacelle's own skin. The tail wheel is fixed.
#[test]
fn the_main_gear_retracts_with_the_flight_model() -> Checked {
    let package = builtin_g4m1_package()?;
    let asset = exterior(&package)?;
    let files = package.build_jsbsim_resolver()?;
    let (aircraft_path, model) = package.jsbsim_model()?;
    let mut block = JsbsimFdmBlock::new(&JsbsimFdmConfig {
        resolver: &files,
        aircraft_path,
        model,
        period: JSBSIM_DEFAULT_PERIOD,
        initial: Geodetic::from_degrees(39.1, -75.6, 2_000.0),
        heading_rad: 0.0,
        speed_m_s: 90.0,
        alpha_rad: 0.04,
        engine_start: EngineStartMode::Running,
    })?;
    let mut fly = |gear_down: bool, steps: usize| -> Result<AirframeArticulation, Box<dyn Error>> {
        block.set_system_controls(SystemControls {
            gear_down,
            ..SystemControls::running_defaults()
        });
        for _ in 0..steps {
            block.step(&KinematicInput {
                controls: ControlInputs {
                    throttle: 0.8,
                    ..ControlInputs::default()
                },
            })?;
        }
        Ok(block.articulation())
    };
    let down = fly(true, 10)?;
    let half = fly(false, 300)?;
    let up = fly(false, 600)?;
    assert!(down.gear_pos_norm > 0.99 && up.gear_pos_norm < 0.01);
    assert!((0.1..0.9).contains(&half.gear_pos_norm));
    for side in ["Left", "Right"] {
        let at = |state, part: &str| lowest(&asset, state, &format!("/Gear/{side}{part}"));
        let (tyre_down, tyre_half, tyre_up) =
            (at(&down, "Tyre"), at(&half, "Tyre"), at(&up, "Tyre"));
        let doors = at(&up, "Door");
        assert!(tyre_down < -2.0, "{side}: down at {tyre_down}");
        assert!(tyre_half > tyre_down + 0.1, "{side}: half at {tyre_half}");
        assert!(tyre_up > tyre_half + 0.1, "{side}: up at {tyre_up}");
        assert!(
            tyre_up > doors,
            "{side}: wheel {tyre_up} under doors {doors}"
        );
        assert!(doors > at(&down, "Door") + 0.1, "{side}: doors open");
    }
    let tail = |state| lowest(&asset, state, "/Gear/TailTyre");
    // The engines shake the whole airframe by millimetres; retraction would be over a metre.
    let tail_moved = (tail(&down) - tail(&up)).abs();
    assert!(tail_moved < 0.02, "tail wheel moved {tail_moved}");
    Ok(())
}

/// Every printed dial of the package gets at least one part that moves with the simulation.
#[test]
fn every_live_dial_has_a_moving_part() -> Checked {
    let package = builtin_g4m1_package()?;
    let pack = package.instrument_pack().ok_or("no instrument pack")?;
    let asset = exterior(&package)?;
    let faces: Vec<_> = asset
        .parts()
        .iter()
        .filter(|p| p.role == PartRole::DisplaySurface && p.needle_channel.is_none())
        .filter(|p| p.prim_path.matches('/').count() == 5)
        .collect();
    assert_eq!(faces.len(), pack.layout.len());
    for face in faces {
        let moving = asset
            .parts()
            .iter()
            .any(|p| p.needle_channel.is_some() && p.prim_path.starts_with(&face.prim_path));
        assert!(moving, "{} has no hand", face.prim_path);
    }
    Ok(())
}
