//! Gives a flight plan to another aircraft.

use super::{FlightPlanRecord, IcaoFlightPlan};
use crate::icao::Field18;
use crate::identity::PilotProfile;
use crate::lifecycle::FilingState;
use crate::traits::FlightPlanAircraft;

#[cfg(test)]
mod tests;

impl FlightPlanRecord {
    /// Plans the flight with `aircraft`. What belongs to the aircraft changes; the route, the
    /// times, the level, the people on board and what the pilot wrote stay.
    ///
    /// A filed plan stays with the aircraft it was filed for: Flight Service takes another one
    /// only in a new plan.
    pub fn use_aircraft(&mut self, aircraft: &dyn FlightPlanAircraft) {
        if !matches!(self.filing, FilingState::Draft) {
            return;
        }
        let of_aircraft =
            IcaoFlightPlan::from_sources(aircraft, &PilotProfile::new(self.owner_user_id.clone()));
        self.aircraft_id = aircraft.vehicle_id().clone();
        self.plan.take_aircraft(&of_aircraft);
        if let Some(standby) = &mut self.standby {
            standby.plan.take_aircraft(&of_aircraft);
        }
    }
}

impl IcaoFlightPlan {
    /// Takes over everything that `other` says about its aircraft.
    fn take_aircraft(&mut self, other: &Self) {
        self.aircraft_id = other.aircraft_id.clone();
        self.aircraft_type = other.aircraft_type.clone();
        self.wake_turbulence = other.wake_turbulence;
        self.equipment_10a = other.equipment_10a.clone();
        self.surveillance_10b = other.surveillance_10b.clone();
        self.cruising_speed = other.cruising_speed;
        let flight = std::mem::take(&mut self.field18);
        self.field18 = Field18 {
            sts: flight.sts,
            dep: flight.dep,
            dest: flight.dest,
            dof: flight.dof,
            eet: flight.eet,
            dle: flight.dle,
            altn: flight.altn,
            ralt: flight.ralt,
            talt: flight.talt,
            rif: flight.rif,
            rmk: flight.rmk,
            ..other.field18.clone()
        };
        self.supplementary.sar = other.supplementary.sar.clone();
        self.supplementary.color_and_markings = other.supplementary.color_and_markings.clone();
        self.supplementary.fuel_endurance = other.supplementary.fuel_endurance;
        if !other.pilot_data.home_base.is_empty() {
            self.pilot_data.home_base = other.pilot_data.home_base.clone();
        }
    }
}
