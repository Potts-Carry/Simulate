use flightbag::VerticalDatum;
use sim_spacetime::{SimInstant, TICKS_PER_SECOND, TickSpan};

use super::{
    AirportLightingController, LightingEnvironment, LightingStep, PclKeyOutcome, PclLevel,
    RunwayLightGroupLevels, TowerLightingOverride,
};
use crate::builtin_airport_database;

fn span_s(seconds: f64) -> TickSpan {
    TickSpan::from_ticks((seconds * TICKS_PER_SECOND as f64).round() as u64)
}

fn clear_day_vfr() -> LightingEnvironment {
    LightingEnvironment {
        sun_elevation_deg: 35.0,
        visibility_m: 30_000.0,
        ceiling_agl_m: None,
        in_cloud_fraction: 0.0,
    }
}

fn clear_night() -> LightingEnvironment {
    LightingEnvironment {
        sun_elevation_deg: -18.0,
        visibility_m: 25_000.0,
        ceiling_agl_m: None,
        in_cloud_fraction: 0.0,
    }
}

fn low_ifr_day() -> LightingEnvironment {
    LightingEnvironment {
        sun_elevation_deg: 25.0,
        visibility_m: 1_200.0,
        ceiling_agl_m: Some(120.0),
        in_cloud_fraction: 0.0,
    }
}

#[test]
fn clear_day_vfr_keeps_surface_and_approach_lights_strictly_off() {
    let db = builtin_airport_database();
    let (_, kdov) = db.by_code("KDOV").unwrap();
    let r01 = kdov
        .landing_runway("01", VerticalDatum::OrthometricMslEgm96)
        .unwrap();
    let ctrl = AirportLightingController::default();
    let levels = ctrl.evaluate(SimInstant::START, &r01, &clear_day_vfr());
    assert_eq!(levels.edge, 0.0);
    assert_eq!(levels.centerline, 0.0);
    assert_eq!(levels.tdz, 0.0);
    assert_eq!(levels.approach_steady, 0.0);
    assert_eq!(levels.approach_flasher, 0.0);
    assert_eq!(levels.reil, 0.0);
    assert!(
        levels.vgsi >= 0.95,
        "towered PAPI remains high-candela in clear daytime"
    );

    // 47N clear day: LIRL strictly off, continuous APAPI active
    let (_, n47) = db.by_code("47N").unwrap();
    let r07 = n47
        .landing_runway("07", VerticalDatum::OrthometricMslEgm96)
        .unwrap();
    let n47_day = ctrl.evaluate(SimInstant::START, &r07, &clear_day_vfr());
    assert_eq!(n47_day.edge, 0.0);
    assert_eq!(n47_day.reil, 0.0);
    assert_eq!(n47_day.centerline, 0.0);
    assert!(n47_day.vgsi > 0.9);

    // N51 clear day: MIRL & REIL off until CTAF PCL, PAPI OPR CONSLY on
    let (_, n51) = db.by_code("N51").unwrap();
    let r04 = n51
        .landing_runway("04", VerticalDatum::OrthometricMslEgm96)
        .unwrap();
    let n51_day = ctrl.evaluate(SimInstant::START, &r04, &clear_day_vfr());
    assert_eq!(n51_day.edge, 0.0);
    assert_eq!(n51_day.reil, 0.0);
    assert!(n51_day.vgsi > 0.9);

    // SMQ clear day: MIRL, REIL, AND PAPI are all PCL-gated on 118.325 -> all strictly 0.0
    let (_, smq) = db.by_code("SMQ").unwrap();
    let r12 = smq
        .landing_runway("12", VerticalDatum::OrthometricMslEgm96)
        .unwrap();
    let smq_day = ctrl.evaluate(SimInstant::START, &r12, &clear_day_vfr());
    assert_eq!(smq_day, RunwayLightGroupLevels::OFF);
    assert!(!smq_day.is_any_active());
}

#[test]
fn night_and_imc_activate_towered_runway_equipment_by_step() {
    let db = builtin_airport_database();
    let (_, kdov) = db.by_code("KDOV").unwrap();
    let r01 = kdov
        .landing_runway("01", VerticalDatum::OrthometricMslEgm96)
        .unwrap();
    let ctrl = AirportLightingController::default();

    let night = ctrl.evaluate(SimInstant::START, &r01, &clear_night());
    assert_eq!(night.edge, LightingStep::Step2.luminance());
    assert_eq!(night.centerline, LightingStep::Step2.luminance());
    assert_eq!(night.tdz, LightingStep::Step2.luminance());
    assert_eq!(night.approach_steady, LightingStep::Step2.luminance());
    assert_eq!(night.reil, 0.0, "KDOV 01 has no REIL");

    let ifr = ctrl.evaluate(SimInstant::START, &r01, &low_ifr_day());
    assert_eq!(ifr.edge, LightingStep::Step5.luminance());
    assert_eq!(ifr.approach_steady, LightingStep::Step5.luminance());
    assert_eq!(ifr.approach_flasher, LightingStep::Step5.luminance());
}

#[test]
fn pcl_frequency_clicks_window_reset_and_15_min_expiry_are_deterministic() {
    let db = builtin_airport_database();
    let (_, smq) = db.by_code("SMQ").unwrap();
    let r12 = smq
        .landing_runway("12", VerticalDatum::OrthometricMslEgm96)
        .unwrap();
    let pcl_khz = r12.lighting_policy.pcl_freq_khz;
    assert_eq!(pcl_khz, Some(118_325));

    let mut ctrl = AirportLightingController::default();
    let t0 = SimInstant::START;

    // Wrong frequency ignored (CTAF 122.8 != SMQ PCL 118.325)
    assert_eq!(
        ctrl.pcl.key_mic(t0, 122_800, pcl_khz),
        PclKeyOutcome::IgnoredWrongFrequency
    );
    assert_eq!(ctrl.pcl.active_level(t0), None);

    // 2 clicks followed by > 5 s gap clears incomplete click count
    assert_eq!(
        ctrl.pcl.key_mic(t0, 118_325, pcl_khz),
        PclKeyOutcome::Counted { clicks: 1 }
    );
    assert_eq!(
        ctrl.pcl.key_mic(t0.advanced(span_s(1.0)), 118_325, pcl_khz),
        PclKeyOutcome::Counted { clicks: 2 }
    );
    let t_after_gap = t0.advanced(span_s(6.5));
    assert_eq!(ctrl.pcl.pending_clicks(t_after_gap), 0);
    assert_eq!(
        ctrl.pcl.key_mic(t_after_gap, 118_325, pcl_khz),
        PclKeyOutcome::Counted { clicks: 1 }
    );
}

#[test]
fn pcl_3_5_7_clicks_rekey_and_15_min_expiry_are_deterministic() {
    let db = builtin_airport_database();
    let (_, smq) = db.by_code("SMQ").unwrap();
    let r12 = smq
        .landing_runway("12", VerticalDatum::OrthometricMslEgm96)
        .unwrap();
    let pcl_khz = r12.lighting_policy.pcl_freq_khz;
    let mut ctrl = AirportLightingController::default();

    // 3 clicks within 5 s -> Low (Step 1, REIL off)
    let t_burst = SimInstant::START.advanced(span_s(20.0));
    for k in 0..2 {
        let _ = ctrl.pcl.key_mic(
            t_burst.advanced(span_s(f64::from(k) * 0.4)),
            118_325,
            pcl_khz,
        );
    }
    let out3 = ctrl
        .pcl
        .key_mic(t_burst.advanced(span_s(0.8)), 118_325, pcl_khz);
    assert_eq!(
        out3,
        PclKeyOutcome::Activated {
            level: PclLevel::Low,
            clicks: 3
        }
    );
    let lv_low = ctrl.evaluate(t_burst.advanced(span_s(1.0)), &r12, &clear_day_vfr());
    assert_eq!(lv_low.edge, LightingStep::Step1.luminance());
    assert_eq!(lv_low.vgsi, LightingStep::Step1.luminance());
    assert_eq!(lv_low.reil, 0.0, "3 clicks leaves REIL off");

    // 2 more clicks inside same 5 s window (total 5) -> Medium (Step 3 + REIL)
    let _ = ctrl
        .pcl
        .key_mic(t_burst.advanced(span_s(1.4)), 118_325, pcl_khz);
    let out5 = ctrl
        .pcl
        .key_mic(t_burst.advanced(span_s(1.8)), 118_325, pcl_khz);
    assert_eq!(
        out5,
        PclKeyOutcome::Activated {
            level: PclLevel::Medium,
            clicks: 5
        }
    );
    let lv_med = ctrl.evaluate(t_burst.advanced(span_s(2.0)), &r12, &clear_day_vfr());
    assert_eq!(lv_med.edge, LightingStep::Step3.luminance());
    assert_eq!(lv_med.reil, LightingStep::Step3.luminance());

    // 2 more clicks inside same 5 s window (total 7) -> High (Step 5 + REIL high)
    let _ = ctrl
        .pcl
        .key_mic(t_burst.advanced(span_s(2.4)), 118_325, pcl_khz);
    let out7 = ctrl
        .pcl
        .key_mic(t_burst.advanced(span_s(2.8)), 118_325, pcl_khz);
    assert_eq!(
        out7,
        PclKeyOutcome::Activated {
            level: PclLevel::High,
            clicks: 7
        }
    );
    let t_high = t_burst.advanced(span_s(2.8));
    let lv_hi = ctrl.evaluate(t_high, &r12, &clear_day_vfr());
    assert_eq!(lv_hi.edge, LightingStep::Step5.luminance());
    assert_eq!(lv_hi.reil, LightingStep::Step5.luminance());
}

#[test]
fn pcl_rekey_switches_level_and_expires_after_15_minutes() {
    let db = builtin_airport_database();
    let (_, smq) = db.by_code("SMQ").unwrap();
    let r12 = smq
        .landing_runway("12", VerticalDatum::OrthometricMslEgm96)
        .unwrap();
    let pcl_khz = r12.lighting_policy.pcl_freq_khz;
    let mut ctrl = AirportLightingController::default();
    let t_high = SimInstant::START.advanced(span_s(20.0));
    for k in 0..7 {
        let _ = ctrl.pcl.key_mic(
            t_high.advanced(span_s(f64::from(k) * 0.3)),
            118_325,
            pcl_khz,
        );
    }
    assert_eq!(
        ctrl.pcl.active_level(t_high.advanced(span_s(2.0))),
        Some(PclLevel::High)
    );

    // Re-keying 3 clicks at +600 s switches back to Low and resets 15-minute countdown
    let t_rekey = t_high.advanced(span_s(600.0));
    for k in 0..3 {
        let _ = ctrl.pcl.key_mic(
            t_rekey.advanced(span_s(f64::from(k) * 0.3)),
            118_325,
            pcl_khz,
        );
    }
    let t_after_rekey = t_rekey.advanced(span_s(0.6));
    assert_eq!(ctrl.pcl.active_level(t_after_rekey), Some(PclLevel::Low));
    // Still active at +14 min (840 s) after re-key, strictly off at +15 min (900 s)
    assert_eq!(
        ctrl.pcl.active_level(t_after_rekey.advanced(span_s(840.0))),
        Some(PclLevel::Low)
    );
    let t_expired = t_after_rekey.advanced(span_s(900.0));
    assert_eq!(ctrl.pcl.active_level(t_expired), None);
    let lv_exp = ctrl.evaluate(t_expired, &r12, &clear_day_vfr());
    assert_eq!(lv_exp, RunwayLightGroupLevels::OFF);
}

#[test]
fn tower_manual_override_forces_off_or_selected_step() {
    let db = builtin_airport_database();
    let (_, kewr) = db.by_code("KEWR").unwrap();
    let r04r = kewr
        .landing_runway("04R", VerticalDatum::OrthometricMslEgm96)
        .unwrap();

    let mut ctrl = AirportLightingController {
        tower_override: TowerLightingOverride::Off,
        ..AirportLightingController::default()
    };
    assert_eq!(
        ctrl.evaluate(SimInstant::START, &r04r, &clear_night()),
        RunwayLightGroupLevels::OFF
    );

    ctrl.tower_override = TowerLightingOverride::Step(4);
    let step4 = ctrl.evaluate(SimInstant::START, &r04r, &clear_day_vfr());
    assert_eq!(step4.edge, LightingStep::Step4.luminance());
    assert_eq!(step4.approach_steady, LightingStep::Step4.luminance());
    assert_eq!(step4.approach_flasher, LightingStep::Step4.luminance());
    assert_eq!(step4.vgsi, LightingStep::Step4.luminance());
    assert_eq!(step4.reil, 0.0, "KEWR 04R has no REIL");
}
