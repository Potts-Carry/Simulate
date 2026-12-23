//! The fighter and trainer instrument panels and displays read the same air in
//! the same frame: each needle stands where its dial's own scale puts the
//! value the head-up display shows, give or take what the mechanism really
//! adds (bench instrument error, the static port's position error, lag).

use std::f64::consts::TAU;

use mbd_airdata::impact_pressure_from_cas_pa;
use sim_core::{ControlInputs, InstrumentNeedles};
use sim_indicate::PointerValues;
use sim_indicate::{AltitudeSource, DisplayAxes, FeedConfig, FlightSample, HeadingMode, StateFeed};
use sim_scenario::SimTimeScale;
use sim_scenery::{AerodromeId, OsmAerodromeDiagram};

use super::*;
use crate::vehicles::FreeFlightVehicle;

const M_S_TO_MPH: f64 = 1.0 / 0.447_04;
const M_TO_FT: f64 = 1.0 / 0.3048;
/// The pack's bench instrument error on the fighter's airspeed indicator.
const ASI_INSTRUMENT_ERROR_MPH: f64 = 2.0;

/// Signed difference `a - b` of two angles, degrees in `(-180, 180]`.
fn angle_diff_deg(a: f64, b: f64) -> f64 {
    let d = (a - b).rem_euclid(TAU).to_degrees();
    if d > 180.0 { d - 360.0 } else { d }
}

/// Every pointer at `value`, the drum at `window`.
fn primary(value: f32, window: Option<f32>) -> PointerValues {
    PointerValues {
        pointers: [Some(value); 4],
        window,
    }
}

fn airborne_p38() -> Flight {
    let mut flight = Flight::new().expect("flight");
    flight
        .select_vehicle(FreeFlightVehicle::JsbsimP38g)
        .expect("P-38G");
    let diagram = OsmAerodromeDiagram::builtin(AerodromeId::NewarkKewr).expect("KEWR");
    flight
        .spawn_at_aerodrome(&diagram, 0, SpawnMode::ShortFinal)
        .expect("short final");
    let cruise = ControlInputs {
        throttle: 0.8,
        ..ControlInputs::default()
    };
    for _ in 0..40 {
        flight
            .advance_by(0.05, cruise, SimTimeScale::RealTime)
            .expect("fly");
    }
    flight
}

#[test]
fn p38_needles_stand_where_their_scales_put_the_hud_airspeed_and_altitude() {
    let flight = airborne_p38();
    let air = flight.onboard_sensors().air_data.expect("air data");
    let mut feed = StateFeed::new(FeedConfig {
        body: sim_geo::BodyEllipsoid::WGS84,
        axes: DisplayAxes::AEROSPACE,
        origin: sim_geo::Geodetic::from_degrees(40.69, -74.17, 0.0),
        origin_id: 1,
        altitude: AltitudeSource::Barometric,
        heading_mode: HeadingMode::EarthMagnetic,
        deviation_scale: sim_indicate::DeviationScaleProfile::GNSS_NAVIGATOR,
    });
    let sample = FlightSample {
        air_data: Some(air),
        ..FlightSample::truth(air.timestamp, flight.vehicle_state())
    };
    let hud = feed.state(&sample).expect("HUD state");
    let hud_air = hud.air.data.expect("HUD air data");
    let hud_mph = f64::from(hud_air.ias_mps.expect("HUD airspeed")) * M_S_TO_MPH;
    let hud_ft = f64::from(hud.altitude.sample_m.expect("HUD altitude")) * M_TO_FT;
    assert!(hud_mph > 80.0, "airborne at {hud_mph} mph");

    let needles = flight.display_articulation().instrument_needles;
    let dials = flight.gauges.dials();
    let angle = |slot: usize, hand: usize| {
        needles.angle_rad(InstrumentNeedles::channel(slot, hand).expect("channel"))
    };

    // Airspeed: the long hand against the dial's own law at the HUD value.
    let asi = &dials.slot(0).expect("airspeed slot").dial;
    let at_hud = asi.pose(&primary(hud_mph as f32, None));
    let expected = f64::from(at_hud.pointers[0].angle_rad);
    let off = angle_diff_deg(angle(0, 0), expected);
    let slope_deg_per_mph = {
        let up = asi.pose(&primary(hud_mph as f32 + 1.0, None));
        angle_diff_deg(f64::from(up.pointers[0].angle_rad), expected)
    };
    let off_mph = off / slope_deg_per_mph;
    assert!(
        (off_mph - ASI_INSTRUMENT_ERROR_MPH).abs() < 1.0,
        "airspeed needle {off_mph:.2} mph from the HUD's {hud_mph:.1} mph"
    );

    // Altitude: all three hands against the HUD value, within the static
    // port's position error, which the HUD's ambient static does not carry.
    let ias = air.value.indicated_airspeed_m_s();
    let cas = air.value.calibrated_airspeed_m_s();
    let port_error_pa = impact_pressure_from_cas_pa(cas) - impact_pressure_from_cas_pa(ias);
    let port_error_ft = port_error_pa.abs() / (air.value.density_kg_m3 * 9.806_65) * M_TO_FT;
    let alt = &dials.slot(1).expect("altimeter slot").dial;
    let at_hud = alt.pose(&primary(hud_ft as f32, Some(29.92)));
    // Spec order, lowest first: ten-thousands, thousands, hundreds.
    for (hand, deg_per_ft) in [(2, 0.36), (1, 0.036), (0, 0.0036)] {
        let expected = f64::from(at_hud.pointers[hand].angle_rad);
        let off_ft = angle_diff_deg(angle(1, hand), expected) / deg_per_ft;
        assert!(
            off_ft.abs() < port_error_ft + 5.0,
            "hand {hand} reads {off_ft:.1} ft from the HUD's {hud_ft:.0} ft \
             (port error {port_error_ft:.1} ft)"
        );
    }
}

#[test]
fn c172_flight_drives_the_panel_and_dual_controls() -> Result<(), Box<dyn std::error::Error>> {
    let mut flight = Flight::new()?;
    flight.select_vehicle(FreeFlightVehicle::JsbsimC172)?;
    let diagram = OsmAerodromeDiagram::builtin(AerodromeId::NewarkKewr)?;
    flight.spawn_at_aerodrome(&diagram, 0, SpawnMode::ShortFinal)?;
    let inputs = ControlInputs {
        throttle: 0.64,
        pitch: 0.13,
        roll: 0.53,
        yaw: 0.21,
    };
    flight.advance_by(0.05, inputs, SimTimeScale::RealTime)?;
    let before = flight.display_articulation().instrument_needles;
    for _ in 0..25 {
        flight.advance_by(0.05, inputs, SimTimeScale::RealTime)?;
    }
    let art = flight.display_articulation();
    let after = art.instrument_needles;
    let dials = flight.gauges.dials();
    assert_eq!(dials.slots().len(), 12);
    let slot = |name| {
        dials
            .slots()
            .iter()
            .find(|d| d.instrument == name)
            .map(|d| d.slot)
            .ok_or("missing GA gauge")
    };
    let needle = |name, hand| InstrumentNeedles::channel(slot(name)?, hand).ok_or("pointer");
    for name in [
        "airspeed",
        "tachometer",
        "vertical_speed",
        "clock",
        "oil_pressure",
        "oil_temperature",
        "turn",
        "fuel",
    ] {
        let n = needle(name, 0)?;
        assert!(after.visible(n) && !after.flagged(slot(name)?), "{name}");
        assert_ne!(before.angle_rad(n), after.angle_rad(n), "stuck {name}");
    }
    let ball = needle("turn", 1)?;
    assert!(after.visible(ball) && (after.angle_rad(ball) - before.angle_rad(ball)).abs() > 1e-4);
    let card = InstrumentNeedles::card_channel(slot("attitude")?, 0).ok_or("card")?;
    let (bank, pitch) = after.card(card);
    assert!(after.card_visible(card) && bank < -0.1 && pitch > 0.0);
    assert_eq!(bank, after.angle_rad(needle("attitude", 0)?));
    let dg = InstrumentNeedles::wheel_channel(slot("heading")?, 0).ok_or("gyro tape")?;
    let mag = InstrumentNeedles::wheel_channel(slot("compass")?, 0).ok_or("compass tape")?;
    assert!(after.drum_live(slot("heading")?) && after.drum_live(slot("compass")?));
    assert!(after.drum_live(slot("altimeter")?));
    assert!((after.wheel(dg) - before.wheel(dg)).abs() > 0.01);
    assert!((after.wheel(dg) + after.wheel(mag)).abs() < 1e-5);
    for hand in 0..2 {
        let n = needle("fuel", hand)?;
        assert!(after.visible(n));
        let lbs = art
            .gauges
            .fuel_tanks_lbs
            .get(hand)
            .copied()
            .flatten()
            .ok_or("tank")?;
        let indicated = (after.angle_rad(n).to_degrees() + 120.) * 28. / 240.;
        assert!((indicated - lbs / 6.).abs() < 0.05);
    }
    assert_eq!(art.cockpit.pitch_norm, inputs.pitch);
    assert_eq!(art.cockpit.roll_norm, inputs.roll);
    assert_eq!(art.cockpit.yaw_norm, inputs.yaw);
    assert_eq!(
        art.cockpit.throttle_norm.first().copied(),
        Some(inputs.throttle)
    );
    Ok(())
}

#[test]
fn fuel_pointers_follow_the_tank_order_when_switching_aircraft()
-> Result<(), Box<dyn std::error::Error>> {
    let mut flight = Flight::new()?;
    for (vehicle, lb_per_gal, panels) in [
        (
            FreeFlightVehicle::JsbsimP38g,
            6.0,
            &[
                ("fuel_quantity_rear", [0, 1]),
                ("fuel_quantity_front", [2, 3]),
            ][..],
        ),
        (FreeFlightVehicle::JsbsimC172, 6.0, &[("fuel", [0, 1])][..]),
        (FreeFlightVehicle::JsbsimC172p, 6.0, &[("fuel", [0, 1])][..]),
        // Tanks 1 and 4 are outboard and lead the flight model's list.
        (
            FreeFlightVehicle::JsbsimWp3d,
            6.7,
            &[("fuel_qty_left", [0, 2]), ("fuel_qty_right", [1, 3])][..],
        ),
    ] {
        flight.select_vehicle(vehicle)?;
        let art = flight.display_articulation();
        let needles = art.instrument_needles;
        for (name, tanks) in panels {
            let face = flight
                .gauges
                .dials()
                .slots()
                .iter()
                .find(|d| d.instrument == *name)
                .ok_or("missing fuel gauge")?;
            assert!(!needles.flagged(face.slot), "{vehicle:?} {name}");
            for (hand, &tank) in tanks.iter().enumerate() {
                let channel = InstrumentNeedles::channel(face.slot, hand).ok_or("fuel pointer")?;
                assert!(needles.visible(channel), "{vehicle:?} {name} {hand}");
                let lbs = art.gauges.fuel_tanks_lbs[tank].ok_or("missing tank")?;
                let expected = face.dial.pose(&primary((lbs / lb_per_gal) as f32, None));
                let angle = f64::from(expected.pointers[hand].angle_rad);
                let delta = angle_diff_deg(needles.angle_rad(channel), angle);
                assert!(
                    delta.abs() < 0.1,
                    "{vehicle:?} {name} {hand} off by {delta}°"
                );
            }
        }
    }
    Ok(())
}
