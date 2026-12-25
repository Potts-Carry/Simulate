//! Flight-plan records and buffer handling shared by the `fpl` bridge tests.

use core::slice;
use std::ffi::CString;

use flightdeck_core::FlightDeckSession;
use flightdeck_map::navdata::NavdataCycleWindow;
use flightdeck_ownship::planet::PlanetaryReference;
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

/// Twenty minutes before [`DEPARTURE`].
pub(super) const NOW: i64 = DEPARTURE - 20 * 60;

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

/// A session with the points of [`v29_database`] and the airports of [`draft`], current at [`NOW`].
pub(super) fn delaware() -> FlightDeckSession {
    let (airport, fix) = (0_u8, 6_u8);
    let points = [
        ("BLARE", fix, 39.367_f64, -75.547_f64),
        ("DQO", fix, 39.678, -75.607),
        ("ENO", fix, 39.231, -75.516),
        ("KDOV", airport, 39.130, -75.466),
        ("KPNE", airport, 40.082, -75.011),
        ("SMYRA", fix, 39.500, -75.577),
    ];
    let mut pack = b"SIMWPT01".to_vec();
    pack.extend(1_u32.to_le_bytes());
    pack.extend((points.len() as u32).to_le_bytes());
    let mut names = Vec::new();
    for (ident, kind, lat, lon) in points {
        let mut padded = [0_u8; 8];
        padded[..ident.len()].copy_from_slice(ident.as_bytes());
        pack.extend(padded);
        pack.extend([kind, ident.len() as u8]);
        pack.extend(b"DE");
        for degrees in [lat, lon] {
            pack.extend(((degrees * 1_000_000.0).round() as i32).to_le_bytes());
        }
        pack.extend((names.len() as u32).to_le_bytes());
        names.extend(ident.bytes());
    }
    pack.extend(names);
    let cycle = NavdataCycleWindow {
        airac_code: "2612".to_owned(),
        effective_date: "2026-11-26".to_owned(),
        effective_from_utc_s: (T0 - 86_400) as f64,
        effective_until_utc_s: (T0 + 86_400) as f64,
    };
    let mut session = FlightDeckSession::new_on(PlanetaryReference::earth_wgs84_egm96()).unwrap();
    assert!(session.load_navdata_simwpt(&pack, cycle));
    session
}

/// Navigation data with one airway: V29 through ENO, BLARE, SMYRA, and DQO.
pub(super) fn v29_database() -> Vec<u8> {
    let name = |ident: &str| {
        let mut padded = [0_u8; 8];
        padded[..ident.len()].copy_from_slice(ident.as_bytes());
        padded
    };
    let fixes = [
        ("ENO", 39.231_f64, -75.516_f64),
        ("BLARE", 39.367, -75.547),
        ("SMYRA", 39.500, -75.577),
        ("DQO", 39.678, -75.607),
    ];
    let mut data = b"FBCIFP01".to_vec();
    data.extend(1_u32.to_le_bytes());
    data.extend(b"2612");
    for count in [1_u32, 4, 0, 0, 0] {
        data.extend(count.to_le_bytes());
    }
    data.extend([0_u8; 12]);
    data.extend(name("V29"));
    data.extend([b'V', 0]);
    data.extend(4_u16.to_le_bytes());
    data.extend(0_u32.to_le_bytes());
    for (ident, lat, lon) in fixes {
        data.extend(name(ident));
        data.extend(b"K6");
        data.extend([1, 0]);
        for degrees in [lat, lon] {
            data.extend(((degrees * 1_000_000.0).round() as i32).to_le_bytes());
        }
        data.extend(25_u16.to_le_bytes());
        data.extend(180_u16.to_le_bytes());
    }
    data
}
