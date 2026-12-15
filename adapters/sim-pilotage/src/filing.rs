//! Bridges [`pilotage_aircraft::AircraftProfile`] and [`pilotage_aircraft::Loading`] into
//! [`icao_fpl::VehiclePerformance`] for unified simulation-to-EFB flight planning.

use icao_fpl::{CruisingLevel, CruisingSpeed, FlightRules, VehiclePerformance};
use pilotage_aircraft::{AircraftProfile, Draw, EnergyStore, Loading};

const MPS_TO_KNOTS: f64 = 1.943_844_492_440_6;

/// Derives EFB [`VehiclePerformance`] (TAS knots, fuel burn L/h, usable fuel L) from a Pilotage profile.
#[must_use]
pub fn performance_from_pilotage(
    profile: &AircraftProfile,
    loading: Option<&Loading>,
) -> VehiclePerformance {
    let knots = (profile.cruise.true_airspeed_mps * MPS_TO_KNOTS)
        .round()
        .clamp(1.0, 3700.0) as u16;
    let fuel_flow_lph = match profile.cruise.draw {
        Draw::FuelFlowLph(lph) if lph.is_finite() && lph > 0.0 => lph,
        _ => 34.0,
    };
    let usable_fuel_l = match (&profile.energy, loading) {
        (_, Some(load)) if !load.fuel_l.is_empty() => {
            Some(load.fuel_l.iter().map(|(_, litres)| *litres).sum::<f64>())
        }
        (EnergyStore::Fuel { tanks, .. }, _) => Some(tanks.iter().map(|t| t.usable_l).sum::<f64>()),
        (EnergyStore::Battery { .. }, _) => None,
    };
    VehiclePerformance {
        cruise_speed: CruisingSpeed::Knots(knots),
        default_level: CruisingLevel::AltitudeHundredsFt(55),
        default_flight_rules: FlightRules::Vfr,
        fuel_flow_lph,
        usable_fuel_l,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pilotage_aircraft::{CruiseModel, Tank};

    #[test]
    fn maps_fuel_aircraft_cruise_and_tanks() {
        let profile = AircraftProfile {
            schema_version: 1,
            type_designator: "C172".to_owned(),
            registration: Some("N172SP".to_owned()),
            source: "test".to_owned(),
            empty_weight_kg: 760.0,
            empty_arm_m: 1.0,
            max_takeoff_weight_kg: 1157.0,
            energy: EnergyStore::Fuel {
                density_kg_per_l: 0.72,
                tanks: vec![
                    Tank {
                        name: "left".to_owned(),
                        arm_m: 1.2,
                        usable_l: 100.0,
                    },
                    Tank {
                        name: "right".to_owned(),
                        arm_m: 1.2,
                        usable_l: 100.0,
                    },
                ],
            },
            stations: Vec::new(),
            cg_envelope: vec![[700.0, 0.8], [1157.0, 0.8], [1157.0, 1.5], [700.0, 1.5]],
            cruise: CruiseModel {
                true_airspeed_mps: 60.0,
                draw: Draw::FuelFlowLph(30.0),
            },
        };
        let perf = performance_from_pilotage(&profile, None);
        assert_eq!(perf.cruise_speed, CruisingSpeed::Knots(117));
        assert_eq!(perf.usable_fuel_l, Some(200.0));
        assert_eq!(
            perf.estimated_endurance(None).map(|d| d.to_hhmm()),
            Some("0640".to_owned())
        );
    }
}
