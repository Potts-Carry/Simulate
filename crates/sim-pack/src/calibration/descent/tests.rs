use super::*;
use jsbsim::MemoryResolver;

#[path = "../../../tests/jet_test_card/fixture.rs"]
mod fixture;

fn setup_twin_jet(bench: &DescentBenchmark) -> (Fdm, bool) {
    let mut r = MemoryResolver::new();
    r.insert(
        "aircraft/generic_twin_jet/generic_twin_jet.xml",
        fixture::AIRCRAFT_XML,
    );
    r.insert(
        "aircraft/generic_twin_jet/engines/generic_turbofan.xml",
        fixture::TURBINE_XML,
    );
    r.insert(
        "aircraft/generic_twin_jet/engines/generic_direct.xml",
        fixture::THRUSTER_XML,
    );
    let mut fdm = Fdm::new().unwrap();
    fdm.set_dt(DT_S);
    fdm.load_model(&r, "aircraft", "generic_twin_jet").unwrap();
    configure_mass_and_overrides(
        &mut fdm,
        bench.gross_mass_kg,
        15_000.0,
        ParameterOverrides::default(),
    )
    .unwrap();
    let target_kcas = schedule_kcas(
        bench.descent_kcas,
        bench.descent_mach,
        bench.pressure_alt_ft,
    );
    let init_ktas = ktas_from_kcas(target_kcas, bench.pressure_alt_ft, bench.isa_dev_c);
    for (prop, val) in [
        ("ic/h-sl-ft", bench.pressure_alt_ft + 1_500.0),
        ("ic/terrain-elevation-ft", -2_000.0),
        ("ic/vt-fps", init_ktas * FPS_PER_KT),
        ("ic/alpha-deg", 1.5),
        ("ic/theta-deg", -4.0),
        ("ic/beta-deg", 0.0),
    ] {
        fdm.set_property(prop, val).unwrap();
    }
    set_if_exists(&mut fdm, "fcs/flap-cmd-norm", 0.0).unwrap();
    set_if_exists(&mut fdm, "fcs/flap-pos-norm", 0.0).unwrap();
    set_if_exists(&mut fdm, "gear/gear-cmd-norm", 0.0).unwrap();
    set_if_exists(&mut fdm, "gear/gear-pos-norm", 0.0).unwrap();
    set_if_exists(&mut fdm, "fcs/speedbrake-cmd-norm", bench.speed_brake_norm).unwrap();
    set_if_exists(&mut fdm, "fcs/speedbrake-pos-norm", bench.speed_brake_norm).unwrap();
    let turbine = prepare_engines(&mut fdm, bench.throttle_norm, 0).unwrap();
    apply_atmosphere(&mut fdm, bench.pressure_alt_ft, bench.isa_dev_c).unwrap();
    fdm.run_ic().unwrap();
    verify_atmosphere(&mut fdm, bench.pressure_alt_ft, bench.isa_dev_c).unwrap();
    (fdm, turbine)
}

fn fly_extended_window(fdm: &mut Fdm, bench: &DescentBenchmark) -> (f64, f64, f64) {
    let mut prev_vc = fdm.get_property("velocities/vc-kts").unwrap();
    let mut int_err = 0.0_f64;
    let (mut he0, mut hg0, mut he1, mut hg1) = (0.0, 0.0, 0.0, 0.0);
    for step in 0..=10_800_u32 {
        let vc = fdm.get_property("velocities/vc-kts").unwrap();
        let vdot = (vc - prev_vc) / DT_S;
        prev_vc = vc;
        let p_alt = fdm.get_property("atmosphere/pressure-altitude").unwrap();
        let tgt = schedule_kcas(bench.descent_kcas, bench.descent_mach, p_alt);
        let err = vc - tgt;
        int_err = (int_err + err * DT_S).clamp(-250.0, 250.0);
        let theta = fdm.get_property("attitude/theta-rad").unwrap();
        let q = fdm.get_property("velocities/q-rad_sec").unwrap();
        let wt = (-0.08 + 0.008 * err + 0.002 * int_err + 0.004 * vdot).clamp(-0.45, 0.20);
        let nu = ((wt - theta) * 2.5 - 1.2 * q).clamp(-1.0, 1.0);
        fdm.set_property("fcs/elevator-cmd-norm", -nu).unwrap();
        set_live_throttle(fdm, bench.throttle_norm, 0).unwrap();
        fdm.run().unwrap();
        if step == 5_400 {
            he0 = energy_height_ft(fdm).unwrap();
            hg0 = fdm.get_property("position/h-sl-ft").unwrap();
        }
        if step == 10_800 {
            he1 = energy_height_ft(fdm).unwrap();
            hg1 = fdm.get_property("position/h-sl-ft").unwrap();
        }
    }
    let dt_s = 5_400.0 * DT_S;
    let energy_sink = ((he0 - he1) / dt_s) * 60.0;
    let geom_sink = ((hg0 - hg1) / dt_s) * 60.0;
    let mid_h = 0.5 * (hg0 + hg1);
    let corrected = energy_sink
        / schedule_accel_factor(bench.descent_kcas, bench.descent_mach, mid_h, 0.0, false);
    (energy_sink, corrected, geom_sink)
}

#[test]
fn twin_jet_descent_rate_matches_actual_height_lost() {
    let bench = DescentBenchmark {
        label: "Clean idle descent FL300".to_owned(),
        pressure_alt_ft: 30_000.0,
        isa_dev_c: 0.0,
        gross_mass_kg: 7_711.0,
        descent_kcas: 260.0,
        descent_mach: Some(0.70),
        throttle_norm: 0.0,
        speed_brake_norm: 0.0,
        target_fpm: 2_500.0,
        min_fpm_only: true,
    };
    let (mut fdm, turbine) = setup_twin_jet(&bench);
    assert!(turbine);
    let (sim_kcas, sim_mach, sim_fpm, actual_h_sink_fpm) =
        fly_descent_hold(&mut fdm, &bench, turbine).unwrap();
    let rel_err = (sim_fpm - actual_h_sink_fpm) / actual_h_sink_fpm;
    println!(
        "same 15 s window: kcas={sim_kcas:.2} mach={sim_mach:.4} reported={sim_fpm:.1} actual_h={actual_h_sink_fpm:.1} rel_err={:+.2}%",
        rel_err * 100.0
    );
    // 5% bound on the 15 s window covers ~3.5% residual speed swing (+0.57 kt
    // in 15 s) plus ~1% bracket drift between 30,000 ft and ~28,565 ft midpoint.
    // Without the acceleration factor this same check fails at +33.52%.
    assert!(
        rel_err.abs() <= 0.05,
        "15 s window: reported {sim_fpm:.1} vs actual {actual_h_sink_fpm:.1} (err={:+.2}%)",
        rel_err * 100.0
    );

    // Over 45..90 s (damping out the residual speed swing) error drops under 2%.
    let (mut fdm_ext, _) = setup_twin_jet(&bench);
    let (raw_e, corrected, geom_sink) = fly_extended_window(&mut fdm_ext, &bench);
    let ext_err = (corrected - geom_sink) / geom_sink;
    println!(
        "extended 45 s window: raw_e={raw_e:.1} corrected={corrected:.1} geom={geom_sink:.1} rel_err={:+.2}%",
        ext_err * 100.0
    );
    assert!(
        ext_err.abs() <= 0.02,
        "45 s window: corrected {corrected:.1} vs geom {geom_sink:.1} (err={:+.2}%)",
        ext_err * 100.0
    );
}
