//! Flight-plan records and buffer handling shared by the `fpl` bridge tests.

use core::slice;
use std::ffi::CString;

use icao_fpl::lifecycle::{FilingAction, apply_lifecycle_action};
use icao_fpl::{
    AerodromeLocation, AircraftTypeDesignator, AvionicsEquipment, CruisingLevel, DepartureSchedule,
    DurationHm, FaaFssPolicy, Field18Defaults, FlightPlanRecord, FlightRules, PilotContact,
    PilotProfile, PlanId, SurvivalAndAppearance, UserId, UserVehicle, VehicleId, VehicleIdentity,
    VehiclePerformance, WakeTurbulenceCategory,
};
use serde::Serialize;
use serde_json::Value;

use crate::bridge::FlightDeckByteBuffer;

/// 2026-12-11 14:40:00 UTC.
pub(super) const T0: i64 = 1_797_000_000;
/// Proposed departure of [`draft`]: 15:30:00 UTC.
pub(super) const DEPARTURE: i64 = T0 + 50 * 60;

/// N918SK, IFR, KDOV to KPNE at 6,000 ft.
pub(super) fn draft() -> FlightPlanRecord {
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
        avionics: AvionicsEquipment::default(),
        field18_defaults: Field18Defaults::default(),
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
    plan.cruising_level = CruisingLevel::AltitudeHundredsFt(60);
    plan.total_eet = Some(DurationHm::from_hm(0, 45));
    plan.supplementary.fuel_endurance = Some(DurationHm::from_hm(4, 30));
    plan.supplementary.persons_on_board = "2".to_owned();
    record
}

/// [`draft`] once filed.
pub(super) fn filed() -> FlightPlanRecord {
    let action = FilingAction::File {
        provider_plan_id: "FS21-918".to_owned(),
        beacon_code: None,
    };
    apply_lifecycle_action(&draft(), action, &FaaFssPolicy::default(), T0).unwrap()
}

/// `value` as a JSON C string.
pub(super) fn json_arg(value: &impl Serialize) -> CString {
    CString::new(serde_json::to_string(value).unwrap()).unwrap()
}

/// Decodes and frees a reply buffer.
pub(super) fn take_json(buf: FlightDeckByteBuffer) -> Value {
    assert!(!buf.ptr.is_null());
    // SAFETY: The buffer came from this crate and is still owned by this function.
    let value = serde_json::from_slice(unsafe { slice::from_raw_parts(buf.ptr, buf.len) }).unwrap();
    // SAFETY: Freed once, after its last use.
    unsafe { crate::bridge::flightdeck_byte_buffer_free(buf) };
    value
}
