//! What the renderer draws of the Spitfire Mk IIa package as its flight model moves: blades
//! or their blur at any speed, wheels that stow in the wings, and the radiator flap.

use std::error::Error;

use glam::{DMat4, DVec3, Vec3};
use sim_core::{
    AirframeArticulation, Block, ControlInputs, EngineStartMode, JSBSIM_DEFAULT_PERIOD,
    JsbsimFdmBlock, JsbsimFdmConfig, KinematicInput, SystemControls,
};
use sim_geo::Geodetic;
use sim_maplibre::{PartRole, SlotCameraRole, UsdAircraftAsset, UsdMeshPart};
use sim_pack::{DirectoryPackageSource, LoadedSyspack};

type Checked = Result<(), Box<dyn Error>>;

const PACKAGE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vehicles/spitfire2a");

fn package() -> Result<LoadedSyspack, Box<dyn Error>> {
    Ok(LoadedSyspack::load(&DirectoryPackageSource::new(PACKAGE))?)
}

/// Lowest and outermost points of the drawn parts whose path contains `name`.
fn bounds(asset: &UsdAircraftAsset, state: &AirframeArticulation, name: &str) -> (f32, f32) {
    let placed = |part: &UsdMeshPart, to_aircraft: DMat4| {
        let to_aircraft = to_aircraft.as_mat4();
        part.vertices
            .iter()
            .map(|v| to_aircraft.transform_point3(Vec3::from(v.position)))
            .fold((f32::INFINITY, 0.0_f32), |(z, x), p| {
                (z.min(p.z), x.max(p.x.abs()))
            })
    };
    asset
        .evaluate_draws(state, SlotCameraRole::External)
        .iter()
        .filter_map(|draw| Some((asset.parts().get(draw.part_index)?, draw)))
        .filter(|(part, _)| part.prim_path.contains(name))
        .map(|(part, draw)| placed(part, draw.part_to_aircraft))
        .fold((f32::INFINITY, 0.0), |(z, x), (low, out)| {
            (z.min(low), x.max(out))
        })
}

/// Solid blades or their blur are drawn, stopped, idling and at power, and the blur's
/// texture coordinates reach from the hub to the blade tips.
#[test]
fn the_propeller_is_drawn_at_every_speed() -> Checked {
    let asset = UsdAircraftAsset::from_syspack_livery(&package()?, "p7666")?;
    for (rpm, role) in [
        (0.0, PartRole::PropellerBlades),
        (200.0, PartRole::PropellerBlades),
        (500.0, PartRole::PropellerDisc),
        (1_430.0, PartRole::PropellerDisc),
    ] {
        let state = AirframeArticulation {
            propeller_rpm: rpm,
            ..AirframeArticulation::default()
        };
        let draws = asset.evaluate_draws(&state, SlotCameraRole::External);
        let drawn = draws
            .iter()
            .filter_map(|d| asset.parts().get(d.part_index))
            .filter(|p| p.role == role)
            .count();
        assert_eq!(drawn, 1, "at {rpm} rpm");
    }
    for disc in asset
        .parts()
        .iter()
        .filter(|p| p.role == PartRole::PropellerDisc)
    {
        let reach = disc
            .vertices
            .iter()
            .map(|v| v.uv.into_iter().map(|c| c * c).sum::<f32>().sqrt())
            .fold(0.0, f32::max);
        assert!((reach - 1.0).abs() < 1e-3, "{}: {reach}", disc.prim_path);
    }
    Ok(())
}

/// Selecting the gear up swings both wheels outward into the wings, where they stay in
/// sight, and the radiator flap follows its lever. The tail wheel is fixed.
#[test]
fn the_gear_and_radiator_flap_move_with_the_flight_model() -> Checked {
    let package = package()?;
    let asset = UsdAircraftAsset::from_syspack_livery(&package, "p7666")?;
    let files = package.build_jsbsim_resolver()?;
    let (aircraft_path, model) = package.jsbsim_model()?;
    let mut block = JsbsimFdmBlock::new(&JsbsimFdmConfig {
        resolver: &files,
        aircraft_path,
        model,
        period: JSBSIM_DEFAULT_PERIOD,
        initial: Geodetic::from_degrees(51.6, 0.2, 2_000.0),
        heading_rad: 0.0,
        speed_m_s: 90.0,
        alpha_rad: 0.02,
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
    let half = fly(false, 270)?;
    let up = fly(false, 700)?;
    assert!(down.gear_pos_norm > 0.99 && up.gear_pos_norm < 0.01);
    for side in ["Left", "Right"] {
        let at = |state| bounds(&asset, state, &format!("/Gear/{side}Tyre"));
        let ((low, inner), (mid, _), (high, outer)) = (at(&down), at(&half), at(&up));
        assert!(low < -1.8, "{side}: down at {low}");
        assert!(mid > low + 0.1 && high > mid + 0.1, "{side}: {mid}, {high}");
        assert!(
            (-0.80..-0.55).contains(&high),
            "{side}: stowed wheel at {high}, not in the wing"
        );
        assert!(outer > inner + 0.7, "{side}: from {inner} out to {outer}");
    }
    let tail = |state| bounds(&asset, state, "/Gear/TailTyre").0;
    let tail_moved = (tail(&down) - tail(&up)).abs();
    assert!(tail_moved < 0.02, "tail wheel moved {tail_moved}");
    let flap = |door: f64| {
        let mut state = up;
        if let Some(position) = state.doors_norm.get_mut(1) {
            *position = door;
        }
        bounds(&asset, &state, "/Cooling/RadiatorFlap").0
    };
    assert!(flap(1.0) < flap(0.0) - 0.05, "the radiator flap stays shut");
    Ok(())
}

/// The Merlin turns its propeller clockwise seen from the cockpit, so the solid blade that
/// points to starboard goes down as the shaft phase grows.
#[test]
fn the_propeller_turns_clockwise_from_the_cockpit() -> Checked {
    const STEP_RAD: f64 = 0.2;
    let asset = UsdAircraftAsset::from_syspack_livery(&package()?, "p7666")?;
    let pose = |phase_rad: f64| {
        let state = AirframeArticulation {
            propeller_rpm: 200.0,
            propeller_sense: 1.0,
            propeller_phase_rad: phase_rad,
            ..AirframeArticulation::default()
        };
        asset
            .evaluate_draws(&state, SlotCameraRole::External)
            .iter()
            .filter_map(|draw| Some((asset.parts().get(draw.part_index)?, draw)))
            .find(|(part, _)| part.role == PartRole::PropellerBlades)
            .map(|(_, draw)| draw.part_to_aircraft)
    };
    let before = pose(0.0).ok_or("no blades")?;
    let after = pose(STEP_RAD).ok_or("no blades")?;
    let starboard = (after * before.inverse()).transform_vector3(DVec3::X);
    let turned = (-starboard.z).atan2(starboard.x);
    assert!((turned - STEP_RAD).abs() < 1e-3, "turned {turned}");
    Ok(())
}

/// Every dial and printed face of the panel is drawn, and each driven dial has a hand or card that moves.
#[test]
fn every_dial_of_the_panel_is_drawn_and_moves() -> Checked {
    let package = package()?;
    let pack = package.instrument_pack().ok_or("no instrument pack")?;
    let asset = UsdAircraftAsset::from_syspack_livery(&package, "p7666")?;
    for entry in &pack.layout {
        let face = format!("/Cockpit/Instruments/{}/{}", entry.slot, entry.instrument);
        let parts = || asset.parts().iter().filter(|p| p.prim_path.contains(&face));
        assert!(parts().next().is_some(), "{face} is not drawn");
        assert!(
            parts().any(|p| p.needle_channel.is_some()),
            "{face} has no hand"
        );
    }
    Ok(())
}

/// Stick, pedals, throttle and undercarriage lever move the drawn parts, each in its real sense.
#[test]
fn the_controls_follow_the_pilot() -> Checked {
    let asset = UsdAircraftAsset::from_syspack_livery(&package()?, "p7666")?;
    let rest = AirframeArticulation::default();
    let shift = |state: &AirframeArticulation, name: &str| -> Result<DVec3, Box<dyn Error>> {
        let centre = |s: &AirframeArticulation| {
            asset
                .evaluate_draws(s, SlotCameraRole::PilotEye)
                .iter()
                .filter_map(|d| Some((asset.parts().get(d.part_index)?, d)))
                .find(|(p, _)| p.prim_path.contains(name))
                .and_then(|(p, d)| {
                    let count = f64::from(u32::try_from(p.vertices.len()).ok()?);
                    let sum: DVec3 = p
                        .vertices
                        .iter()
                        .map(|v| Vec3::from(v.position).as_dvec3())
                        .sum();
                    Some(d.part_to_aircraft.transform_point3(sum / count))
                })
                .ok_or_else(|| format!("{name} is not drawn"))
        };
        Ok(centre(state)? - centre(&rest)?)
    };
    let mut state = AirframeArticulation::default();
    state.cockpit.pitch_norm = 1.0;
    state.cockpit.yaw_norm = 1.0;
    let grip = shift(&state, "/Cockpit/SpadeGrip")?;
    assert!(grip.y < -0.08, "stick back moves the grip by {grip}");
    let (left, right) = (
        shift(&state, "/Cockpit/PedalLeft")?,
        shift(&state, "/Cockpit/PedalRight")?,
    );
    assert!(left.y < -0.05 && right.y > 0.05, "pedals {left}, {right}");
    let mut banked = AirframeArticulation::default();
    banked.cockpit.roll_norm = 1.0;
    assert!(shift(&banked, "/Cockpit/SpadeGrip")?.x > 0.03);
    // Only the spade turns sideways; the column below its joint stays.
    assert!(shift(&banked, "/Cockpit/ColumnCables")?.length() < 1e-6);
    let mut open = AirframeArticulation::default();
    let mut shut = AirframeArticulation::default();
    open.cockpit.throttle_norm = [1.0; 2];
    shut.cockpit.throttle_norm = [0.0; 2];
    let pushed = shift(&open, "/Cockpit/ThrottleKnob")? - shift(&shut, "/Cockpit/ThrottleKnob")?;
    assert!(pushed.y > 0.10, "throttle moves by {pushed}");
    let (mut down, mut up) = (
        AirframeArticulation::default(),
        AirframeArticulation::default(),
    );
    down.cockpit.gear_lever_down = true;
    up.cockpit.gear_lever_down = false;
    let raised =
        shift(&up, "/Cockpit/UndercarriageGrip")? - shift(&down, "/Cockpit/UndercarriageGrip")?;
    assert!(
        raised.length() > 0.10,
        "undercarriage lever moves by {raised}"
    );
    Ok(())
}
