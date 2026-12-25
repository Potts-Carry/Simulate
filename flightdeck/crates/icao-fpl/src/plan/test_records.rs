//! Flight-plan records shared by the crate's unit tests.

use crate::icao::{AerodromeLocation, CruisingLevel, CruisingSpeed, DurationHm, FlightRules};
use crate::identity::{PilotContact, PilotProfile, UserId};
use crate::lifecycle::FilingState;
use crate::plan::{DepartureSchedule, FlightPlanRecord, PlanId};
use crate::vehicle::{
    AircraftTypeDesignator, AvionicsEquipment, ComNavEquipment, Field18Defaults,
    SurveillanceEquipment, SurvivalAndAppearance, UserVehicle, VehicleId, VehicleIdentity,
    VehiclePerformance, WakeTurbulenceCategory,
};

/// 2026-12-11 14:40:00 UTC.
pub(crate) const T0: i64 = 1_797_000_000;
/// Proposed departure of [`ifr_draft`]: 2026-12-11 15:30:00 UTC.
pub(crate) const DEPARTURE: i64 = T0 + 50 * 60;

/// A complete, valid IFR draft: N918SK, KDOV to KPNE at 6,000 ft.
pub(crate) fn ifr_draft() -> FlightPlanRecord {
    let user = UserId::new("u-918").unwrap();
    let vehicle = UserVehicle {
        id: VehicleId::new("v-918").unwrap(),
        owner_user_id: user.clone(),
        display_name: "Skylane".to_owned(),
        is_default: true,
        identity: VehicleIdentity {
            registration: "N918SK".to_owned(),
            default_callsign: None,
            aircraft_type: AircraftTypeDesignator::Icao("C182".to_owned()),
            wake_turbulence: WakeTurbulenceCategory::Light,
            icao24_hex: None,
            home_base: None,
        },
        avionics: AvionicsEquipment {
            com_nav: ComNavEquipment::parse_strict("SDFGR").unwrap(),
            surveillance: SurveillanceEquipment::parse_strict("LB1").unwrap(),
        },
        field18_defaults: Field18Defaults {
            pbn: vec!["B2".to_owned(), "C2".to_owned(), "D2".to_owned()],
            ..Field18Defaults::default()
        },
        sar: SurvivalAndAppearance {
            color_and_markings: "WHITE:BLUE".to_owned(),
            ..SurvivalAndAppearance::default()
        },
        performance: VehiclePerformance::default(),
    };
    let mut pilot = PilotProfile::new(user.clone());
    pilot.contact = PilotContact {
        full_name: "Jane Pilot".to_owned(),
        phone: "5550100".to_owned(),
        home_base: "KDOV".to_owned(),
        home_base_phone: None,
    };
    let mut record =
        FlightPlanRecord::new_draft(PlanId::new("p-918").unwrap(), user, &vehicle, &pilot, T0);
    let plan = &mut record.plan;
    plan.flight_rules = FlightRules::Ifr;
    plan.departure = Some(AerodromeLocation::parse("KDOV").unwrap());
    plan.destination = Some(AerodromeLocation::parse("KPNE").unwrap());
    plan.departure_schedule = DepartureSchedule {
        departure_utc_unix: Some(DEPARTURE),
        tz_offset_minutes: 0,
        tz_label: "UTC".to_owned(),
    };
    plan.route_raw = "ENO V29 DQO".to_owned();
    plan.cruising_speed = CruisingSpeed::Knots(140);
    plan.cruising_level = CruisingLevel::AltitudeHundredsFt(60);
    plan.total_eet = Some(DurationHm::from_hm(0, 45));
    plan.supplementary.fuel_endurance = Some(DurationHm::from_hm(4, 30));
    plan.supplementary.persons_on_board = "2".to_owned();
    record
}

/// [`ifr_draft`] as Flight Service holds it after filing.
pub(crate) fn ifr_filed() -> FlightPlanRecord {
    let draft = ifr_draft();
    let filed = crate::lifecycle::install_filed(
        &draft,
        "FS21-918".to_owned(),
        None,
        &crate::policy::FaaFssPolicy::default(),
        T0,
    );
    assert!(matches!(filed.filing, FilingState::Filed(_)));
    filed
}

/// Airway data with one airway: V29 through ENO, BLARE, SMYRA, and DQO, flown either way.
pub(crate) fn v29(airway: &str, from: &str, to: &str) -> Option<Vec<String>> {
    let along = ["ENO", "BLARE", "SMYRA", "DQO"];
    let at = |point| along.iter().position(|p| *p == point);
    let (start, end) = (at(from)?, at(to)?);
    let mut flown = along.get(start.min(end)..=start.max(end))?.to_vec();
    if start > end {
        flown.reverse();
    }
    (airway == "V29").then(|| flown.into_iter().map(str::to_owned).collect())
}
