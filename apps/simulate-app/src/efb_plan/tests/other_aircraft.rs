//! Approach and landing of aircraft that fly faster than the C172.

use super::*;
use crate::vehicles::FreeFlightVehicle;

/// Where and how a landing touched down and ended, in the runway's axes.
#[derive(Debug, Default)]
struct Landing {
    touchdown_along_m: f64,
    touchdown_sink_m_s: f64,
    touchdown_speed_m_s: f64,
    stop_along_m: f64,
    stop_right_m: f64,
    all_wheels_down: bool,
    phase: Option<EfbAutopilotPhase>,
}

/// Flies `vehicle` from 8 km out to runway 22L of KEWR and lets it roll out. The gear stays as
/// the start in the air leaves it, unless the autopilot asks for it.
fn land(vehicle: FreeFlightVehicle) -> Landing {
    let (catalog, surface) = seeded_catalog_and_surface();
    let mut flight = Flight::with_surface(surface.clone()).unwrap();
    flight.select_vehicle(vehicle).unwrap();
    flight.set_sensor_realism(SensorRealism::Ideal);
    let (mut ws, _, _, _) = workspace_with_omni("KTEB KEWR/22L");
    let (record, rwy) = ws.destination_landing_runway(&catalog, &surface).unwrap();
    flight
        .spawn_at_landing_station(&record, "22L", -8000.0)
        .unwrap();
    let envelope = flight.resolved_airspeed_envelope();
    ws.autopilot.fly_by(envelope.as_ref());
    ws.autopilot.engage();
    let thr = sim_scenery::position_to_geodetic(rwy.threshold);
    let (thr_ecef, frame) = (geodetic_to_ecef(&thr), LocalFrame::at(&thr));
    let (sin_b, cos_b) = rwy.true_bearing_rad.sin_cos();
    let mut landing = Landing::default();
    for _ in 0..(200 * 60) {
        let state = flight.estimated_vehicle_state();
        let art = flight.articulation();
        let geo = ecef_to_geodetic(state.position_ecef);
        ws.update_sequencing([geo.lat_deg(), geo.lon_deg()]);
        let und = surface.geoid_undulation_m(geo.lat_rad, geo.lon_rad);
        let out = ws
            .autopilot
            .step(
                &state,
                &art,
                &ws.tokens,
                ws.progress,
                Some(&rwy),
                und,
                1.0 / 60.0,
            )
            .unwrap();
        flight.update_system_controls(|sys| {
            sys.gear_down |= out.gear_down;
            sys.flaps_norm = out.flaps_norm;
            sys.wheel_brake_norm = out.wheel_brake_norm;
        });
        let enu = frame.ecef_to_enu_vector(state.position_ecef - thr_ecef);
        let speed_m_s = state.velocity_ecef.length();
        let along_m = enu.y * cos_b + enu.x * sin_b;
        if !art.gear_wow.contains(&true) {
            landing.touchdown_along_m = along_m;
            landing.touchdown_sink_m_s = -state.velocity_ecef.dot(frame.up());
            landing.touchdown_speed_m_s = speed_m_s;
        }
        landing.phase = Some(out.phase);
        if out.phase == EfbAutopilotPhase::Rollout && speed_m_s < 0.2 {
            landing.stop_along_m = along_m;
            landing.stop_right_m = enu.x * cos_b - enu.y * sin_b;
            landing.all_wheels_down = art.gear_wow == [true; 3];
            break;
        }
        flight
            .advance_by(1.0 / 60.0, out.controls, SimTimeScale::RealTime)
            .unwrap();
    }
    landing
}

#[test]
fn faster_aircraft_land_at_their_own_speeds_with_the_gear_down() {
    for (vehicle, speeds_m_s) in [
        (FreeFlightVehicle::JsbsimLongitude, 60.0..75.0),
        (FreeFlightVehicle::JsbsimWp3d, 70.0..92.0),
        (FreeFlightVehicle::JsbsimP38g, 44.0..58.0),
    ] {
        let landing = land(vehicle);
        assert!(
            landing.phase == Some(EfbAutopilotPhase::Rollout)
                && landing.all_wheels_down
                && (0.0..600.0).contains(&landing.touchdown_along_m)
                && landing.touchdown_sink_m_s < 4.0
                && speeds_m_s.contains(&landing.touchdown_speed_m_s)
                && landing.stop_along_m < 1_500.0
                && landing.stop_right_m.abs() < 5.0,
            "{vehicle:?}: {landing:?}"
        );
    }
}
