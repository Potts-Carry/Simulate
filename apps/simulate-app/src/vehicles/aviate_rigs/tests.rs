use glam::DVec3;
use sim_core::{ControlInputs, VehicleState};
use sim_geo::{BodyEllipsoid, Geodetic, LocalFrame, UtcTime};
use sim_scenario::ScenarioProfile;

use super::{build_aviate_x500, step_aviate_x500};
use crate::vehicles::{FreeFlightPlant, FreeFlightVehicle};
use crate::weather_rig::SharedWeatherField;
use crate::world_surface::WorldSurfaceHandle;

fn signed_angle_diff_deg(a_deg: f64, b_deg: f64) -> f64 {
    (a_deg - b_deg + 180.0).rem_euclid(360.0) - 180.0
}

fn true_heading_deg(frame: &LocalFrame, state: &VehicleState) -> f64 {
    let nose_ned = frame.ecef_to_ned_vector(state.attitude * DVec3::X);
    nose_ned.y.atan2(nose_ned.x).to_degrees().rem_euclid(360.0)
}

#[test]
fn x500_spawns_and_holds_newark_rwy_22l_true_heading() {
    let origin = Geodetic::from_degrees(40.69, -74.17, 5.0);
    let rwy_22l_true_deg = 206.0_f64;
    let heading_rad = rwy_22l_true_deg.to_radians();
    let frame = LocalFrame::at(&origin);
    let surface = WorldSurfaceHandle::new();

    let utc = UtcTime::from_unix_seconds(ScenarioProfile::CorridorNominalCruise.start_utc_unix_s());
    let mut airborne = FreeFlightPlant::new_at(
        FreeFlightVehicle::AviateX500Direct,
        origin,
        heading_rad,
        5.0,
        utc,
    )
    .expect("airborne x500");
    let ground = FreeFlightPlant::new_on_ground(
        FreeFlightVehicle::AviateX500Direct,
        origin,
        heading_rad,
        false,
        utc,
    )
    .expect("ground-hover x500");

    assert!(
        signed_angle_diff_deg(
            true_heading_deg(&frame, &airborne.state()),
            rwy_22l_true_deg
        )
        .abs()
            < 1.0
    );
    assert!(
        signed_angle_diff_deg(true_heading_deg(&frame, &ground.state()), rwy_22l_true_deg).abs()
            < 1.0
    );

    let hover = ControlInputs {
        throttle: 0.5,
        ..ControlInputs::default()
    };
    for _ in 0..200 {
        airborne.step(hover, &surface).expect("hover step");
    }
    let settled_deg = true_heading_deg(&frame, &airborne.state());
    assert!(
        signed_angle_diff_deg(settled_deg, rwy_22l_true_deg).abs() < 1.0,
        "hover heading drifted to {settled_deg:.2}°T instead of {rwy_22l_true_deg:.1}°T"
    );
}

#[test]
fn x500_forward_stick_accelerates_on_nose_and_stops_without_windup() {
    let origin = Geodetic::from_degrees(40.69, -74.17, 115.0);
    let rwy_22l_true_deg = 206.0_f64;
    let heading_rad = rwy_22l_true_deg.to_radians();
    let origin_ecef = BodyEllipsoid::WGS84.geodetic_to_fixed(&origin);
    let frame = LocalFrame::at(&origin);
    let wx = SharedWeatherField::default();
    let mut rig = build_aviate_x500(origin, heading_rad, &wx).expect("x500 rig");

    let forward = ControlInputs {
        pitch: -1.0,
        roll: 0.0,
        yaw: 0.0,
        throttle: 0.5,
    };
    for _ in 0..1_200 {
        step_aviate_x500(&mut rig, forward).expect("forward step");
    }

    let mid = rig.body.output();
    let vel_ned = frame.ecef_to_ned_vector(mid.velocity_ecef);
    let horiz_speed_m_s = vel_ned.x.hypot(vel_ned.y);
    let track_deg = vel_ned.y.atan2(vel_ned.x).to_degrees().rem_euclid(360.0);
    assert!(
        horiz_speed_m_s > 7.5,
        "expected >14.5 kt (7.5 m/s) after 3 s full forward stick, got {horiz_speed_m_s:.2} m/s"
    );
    assert!(
        signed_angle_diff_deg(track_deg, rwy_22l_true_deg).abs() < 2.0,
        "ground track {track_deg:.2}°T skewed off nose {rwy_22l_true_deg:.1}°T"
    );

    let release_pos_ned = frame.ecef_to_ned_vector(mid.position_ecef - origin_ecef);
    let (fwd_sin, fwd_cos) = heading_rad.sin_cos();
    let neutral = ControlInputs {
        throttle: 0.5,
        ..ControlInputs::default()
    };
    let mut speed_at_0p35s = 0.0_f64;
    let mut min_along_vel_m_s = f64::INFINITY;
    for step in 0..1_600_u32 {
        step_aviate_x500(&mut rig, neutral).expect("braking step");
        let v = frame.ecef_to_ned_vector(rig.body.output().velocity_ecef);
        if step == 140 {
            speed_at_0p35s = v.x.hypot(v.y);
        }
        min_along_vel_m_s = min_along_vel_m_s.min(v.x * fwd_cos + v.y * fwd_sin);
    }

    let stopped = rig.body.output();
    let end_vel_ned = frame.ecef_to_ned_vector(stopped.velocity_ecef);
    let end_pos_ned = frame.ecef_to_ned_vector(stopped.position_ecef - origin_ecef);
    let braking_dist_m =
        (end_pos_ned.x - release_pos_ned.x).hypot(end_pos_ned.y - release_pos_ned.y);
    assert!(
        speed_at_0p35s < horiz_speed_m_s,
        "stick release did not start decelerating promptly ({speed_at_0p35s:.2} vs {horiz_speed_m_s:.2} m/s)"
    );
    assert!(
        end_vel_ned.length() < 0.25 && rig.holding_position,
        "expected latched hover <0.25 m/s, got {:.3} m/s (holding={})",
        end_vel_ned.length(),
        rig.holding_position
    );
    assert!(
        braking_dist_m < 20.0 && min_along_vel_m_s > -0.5,
        "unexpected braking rollout {braking_dist_m:.2} m or reverse snap {min_along_vel_m_s:.2} m/s"
    );
}

#[test]
fn x500_remote_takeoff_velocity_hold_and_land_with_skid_contact() {
    let origin = Geodetic::from_degrees(39.1582, -75.5244, 15.0);
    let frame = LocalFrame::at(&origin);
    let wx = SharedWeatherField::default();
    let mut rig = build_aviate_x500(origin, 0.0, &wx).expect("x500 rig");
    rig.set_ground_elevation_m(12.0);
    let neutral = ControlInputs {
        throttle: 0.5,
        ..ControlInputs::default()
    };

    rig.set_gimbal_state(0.35, -0.45, 0.02, 2.0);
    assert_eq!(rig.gimbal_state(), (0.35, -0.45, 0.02, 2.0));

    rig.command_takeoff(6.0);
    for _ in 0..2_400 {
        rig.step_with_controls(neutral).expect("takeoff step");
    }
    let takeoff_geo = BodyEllipsoid::WGS84.fixed_to_geodetic(rig.body.output().position_ecef);
    let takeoff_agl = takeoff_geo.height_m - rig.ground_elevation_m();
    assert!(
        takeoff_agl > 4.5 && takeoff_agl < 7.5,
        "expected climb near 6 m AGL, got {takeoff_agl:.2} m"
    );

    rig.set_remote_velocity_ned(Some([4.0, 0.0, 0.0]), 0.0);
    for _ in 0..800 {
        rig.step_with_controls(neutral).expect("remote vel step");
    }
    let vel_ned = frame.ecef_to_ned_vector(rig.body.output().velocity_ecef);
    assert!(
        vel_ned.x > 2.5,
        "expected forward remote velocity response, got {vel_ned:?}"
    );
    rig.clear_remote_command();

    rig.command_land();
    let mut touch_ticks = 0_u32;
    let mut min_agl = f64::INFINITY;
    let mut max_contact = false;
    for _ in 0..8_000 {
        rig.step_with_controls(neutral).expect("land step");
        touch_ticks = touch_ticks.wrapping_add(1);
        let g = BodyEllipsoid::WGS84.fixed_to_geodetic(rig.body.output().position_ecef);
        let agl = g.height_m - rig.ground_elevation_m();
        min_agl = min_agl.min(agl);
        max_contact |= rig.in_ground_contact();
        if !rig.is_armed() {
            break;
        }
    }
    let end_geo = BodyEllipsoid::WGS84.fixed_to_geodetic(rig.body.output().position_ecef);
    let end_agl = end_geo.height_m - rig.ground_elevation_m();
    let end_v = frame.ecef_to_ned_vector(rig.body.output().velocity_ecef);
    assert!(
        !rig.is_armed(),
        "expected automatic disarm upon landing touchdown (ticks={touch_ticks}, end_agl={end_agl:.3}m, min_agl={min_agl:.3}m, contact={max_contact}, vel_ned={end_v:?}, speeds={:?})",
        rig.rotor_speeds_rad_s()
    );
    for _ in 0..400 {
        rig.step_with_controls(neutral).expect("settle step");
    }
    let landed_geo = BodyEllipsoid::WGS84.fixed_to_geodetic(rig.body.output().position_ecef);
    let landed_agl = landed_geo.height_m - rig.ground_elevation_m();
    assert!(
        landed_agl > 0.08 && landed_agl < 0.25,
        "expected skids resting on ground plane, got {landed_agl:.3} m AGL"
    );
}

#[test]
fn x500_ground_spawn_rests_flush_on_skids_without_floating() {
    let origin = Geodetic::from_degrees(40.69, -74.17, 5.0);
    let utc = UtcTime::from_unix_seconds(ScenarioProfile::CorridorNominalCruise.start_utc_unix_s());
    let mut ground = FreeFlightPlant::new_on_ground(
        FreeFlightVehicle::AviateX500Direct,
        origin,
        206.0_f64.to_radians(),
        true,
        utc,
    )
    .expect("ground x500");
    let init_agl = ground.state().position_ecef.length()
        - BodyEllipsoid::WGS84.geodetic_to_fixed(&origin).length();
    assert!(
        (init_agl - sim_aviate::X500_SKID_BELOW_CG_M).abs() < 0.01,
        "expected initial CG at skid height ({:.3} m), got {init_agl:.3} m",
        sim_aviate::X500_SKID_BELOW_CG_M
    );
    let surface = WorldSurfaceHandle::new();
    let idle = ControlInputs {
        throttle: 0.5,
        ..ControlInputs::default()
    };
    for _ in 0..100 {
        ground.step(idle, &surface).expect("ground idle step");
    }
    let settled_geo = BodyEllipsoid::WGS84.fixed_to_geodetic(ground.state().position_ecef);
    let settled_agl = settled_geo.height_m - origin.height_m;
    assert!(
        settled_agl > 0.10 && settled_agl < 0.35,
        "expected ground-spawned X500 to stay near runway skid height, got {settled_agl:.3} m"
    );
}

/// Flat land at the ellipsoid with a wall of `top_m` between 100 and 130 m from `about`.
struct Walled {
    about: Geodetic,
    top_m: f64,
}

impl sim_rf::RadarSurface for Walled {
    fn patch(
        &self,
        position: &Geodetic,
    ) -> Result<Option<sim_rf::SurfacePatch>, sim_scenery::SceneryError> {
        let low = |place: &Geodetic| {
            BodyEllipsoid::WGS84.geodetic_to_fixed(&Geodetic {
                height_m: 0.0,
                ..*place
            })
        };
        let away = low(&self.about).distance(low(position));
        Ok(Some(sim_rf::SurfacePatch {
            height_m: if (100.0..130.0).contains(&away) {
                self.top_m
            } else {
                0.0
            },
            kind: sim_rf::SurfaceKind::Land,
        }))
    }
}

/// Seconds after take-off, distance from home, height over home and whether the link holds,
/// for a drone whose pilot pushes the stick forward at a wall that only radio meets.
fn flown_at_a_wall(top_m: f64) -> Vec<(f64, f64, f64, bool)> {
    let origin = Geodetic::from_degrees(40.69, -74.17, 12.0);
    let wx = SharedWeatherField::default();
    let mut rig = build_aviate_x500(origin, 0.0, &wx).expect("x500");
    let wall = Walled {
        about: origin,
        top_m,
    };
    let frame = LocalFrame::at(&origin);
    let home = BodyEllipsoid::WGS84.geodetic_to_fixed(&origin);
    let mut track = Vec::new();
    for step in 0..120 * 400_u32 {
        let scene = sim_rf::RfScene {
            air: &sim_atmosphere::StandardAtmosphere,
            surface: &wall,
            emitters: &[],
            utc: UtcTime::from_unix_seconds(0.0),
        };
        rig.step_datalink(scene).expect("a link over flat land");
        let hears = rig.hears_operator();
        let controls = ControlInputs {
            pitch: if hears && track.len() < 40 { -0.7 } else { 0.0 },
            throttle: 0.5,
            ..ControlInputs::default()
        };
        step_aviate_x500(&mut rig, controls).expect("a step");
        if step.is_multiple_of(400) {
            let ned = frame.ecef_to_ned_vector(rig.body.output().position_ecef - home);
            track.push((f64::from(step) / 400.0, ned.x.hypot(ned.y), -ned.z, hears));
        }
    }
    track
}

/// Free space takes 73 dB at 120 m, and bending over the hill 36 dB more. The radio can lose
/// 129 dB.
#[test]
fn a_hill_close_by_does_not_cut_the_link() {
    let track = flown_at_a_wall(40.0);
    assert!(track.iter().all(|(.., hears)| *hears));
    let farthest = track.iter().map(|point| point.1).fold(0.0, f64::max);
    assert!(farthest > 200.0, "{farthest:.0} m");
}

#[test]
fn a_drone_that_nobody_hears_climbs_and_comes_home() {
    let track = flown_at_a_wall(3_000.0);
    let lost = track.iter().position(|(.., hears)| !hears).expect("shadow");
    let (_, lost_m, low_m, _) = track[lost];
    assert!(
        (110.0..220.0).contains(&lost_m) && low_m < 20.0,
        "{lost_m} m out, {low_m} m high"
    );
    let across = track[lost..]
        .iter()
        .find(|point| point.1 < lost_m - 10.0)
        .expect("a way back");
    assert!(across.2 > 50.0, "sets off {:.0} m high", across.2);
    let (_, away_m, _, hears) = *track.last().expect("track");
    assert!(hears, "in front of the wall its operator has it back");
    assert!(away_m > 50.0, "and it waits there, {away_m:.0} m out");
}
