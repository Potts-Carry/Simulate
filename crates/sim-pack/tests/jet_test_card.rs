//! Integration tests for turbine-powered and transport-category test cards
//! using a generic, synthetic twin-turbofan JSBSim package defined in memory.

use std::collections::BTreeMap;

use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use sim_pack::{
    CALIBRATION_SUITE_ASSET, CalibrationSuite, LoadedSyspack, MemoryPackageSource,
    evaluate_package, evaluate_package_against,
};

const THRUSTER_XML: &str = r#"<?xml version="1.0"?>
<direct name="generic_direct"/>
"#;

const TURBINE_XML: &str = r#"<?xml version="1.0"?>
<turbine_engine name="generic_turbofan">
  <milthrust>4000.0</milthrust>
  <bypassratio>3.5</bypassratio>
  <tsfc>0.55</tsfc>
  <bleed>0.03</bleed>
  <idlen1>24.0</idlen1>
  <idlen2>52.0</idlen2>
  <maxn1>100.0</maxn1>
  <maxn2>100.0</maxn2>
  <augmented>0</augmented>
  <injected>0</injected>
  <function name="IdleThrust">
    <table>
      <independentVar lookup="row">velocities/mach</independentVar>
      <independentVar lookup="column">atmosphere/density-altitude</independentVar>
      <tableData>
           0.0  20000.0  45000.0
        0.0  0.05   0.04   0.03
        0.5  0.02   0.02   0.01
        0.9  0.00   0.00   0.00
      </tableData>
    </table>
  </function>
  <function name="MilThrust">
    <table>
      <independentVar lookup="row">velocities/mach</independentVar>
      <independentVar lookup="column">atmosphere/density-altitude</independentVar>
      <tableData>
           0.0  20000.0  40000.0  50000.0
        0.0  1.00   0.62   0.30   0.19
        0.4  0.86   0.54   0.26   0.17
        0.8  0.82   0.52   0.25   0.16
      </tableData>
    </table>
  </function>
</turbine_engine>
"#;

const AIRCRAFT_XML: &str = r#"<?xml version="1.0"?>
<fdm_config name="generic_twin_jet" version="2.0" release="ALPHA">
  <metrics>
    <wingarea unit="FT2">300.0</wingarea>
    <wingspan unit="FT">52.0</wingspan>
    <chord unit="FT">6.0</chord>
    <htailarea unit="FT2">75.0</htailarea>
    <htailarm unit="FT">20.0</htailarm>
    <vtailarea unit="FT2">45.0</vtailarea>
    <vtailarm unit="FT">19.0</vtailarm>
    <location name="AERORP" unit="IN"><x>300.0</x><y>0.0</y><z>0.0</z></location>
    <location name="EYEPOINT" unit="IN"><x>120.0</x><y>-16.0</y><z>24.0</z></location>
    <location name="VRP" unit="IN"><x>300.0</x><y>0.0</y><z>0.0</z></location>
  </metrics>
  <mass_balance>
    <ixx unit="SLUG*FT2">12000.0</ixx>
    <iyy unit="SLUG*FT2">32000.0</iyy>
    <izz unit="SLUG*FT2">40000.0</izz>
    <ixz unit="SLUG*FT2">1500.0</ixz>
    <emptywt unit="LBS">11000.0</emptywt>
    <location name="CG" unit="IN"><x>300.0</x><y>0.0</y><z>0.0</z></location>
    <pointmass name="payload">
      <weight unit="LBS">2000.0</weight>
      <location name="POINTMASS" unit="IN"><x>295.0</x><y>0.0</y><z>0.0</z></location>
    </pointmass>
  </mass_balance>
  <ground_reactions>
    <contact type="BOGEY" name="NOSE">
      <location unit="IN"><x>110.0</x><y>0.0</y><z>-56.0</z></location>
      <static_friction>0.65</static_friction>
      <dynamic_friction>0.50</dynamic_friction>
      <rolling_friction>0.025</rolling_friction>
      <spring_coeff unit="LBS/FT">12000.0</spring_coeff>
      <damping_coeff unit="LBS/FT/SEC">3500.0</damping_coeff>
      <max_steer unit="DEG">45.0</max_steer>
      <brake_group>NONE</brake_group>
      <retractable>1</retractable>
    </contact>
    <contact type="BOGEY" name="LEFT_MAIN">
      <location unit="IN"><x>316.0</x><y>-72.0</y><z>-56.0</z></location>
      <static_friction>0.60</static_friction>
      <dynamic_friction>0.45</dynamic_friction>
      <rolling_friction>0.025</rolling_friction>
      <spring_coeff unit="LBS/FT">24000.0</spring_coeff>
      <damping_coeff unit="LBS/FT/SEC">6500.0</damping_coeff>
      <max_steer unit="DEG">0.0</max_steer>
      <brake_group>LEFT</brake_group>
      <retractable>1</retractable>
    </contact>
    <contact type="BOGEY" name="RIGHT_MAIN">
      <location unit="IN"><x>316.0</x><y>72.0</y><z>-56.0</z></location>
      <static_friction>0.60</static_friction>
      <dynamic_friction>0.45</dynamic_friction>
      <rolling_friction>0.025</rolling_friction>
      <spring_coeff unit="LBS/FT">24000.0</spring_coeff>
      <damping_coeff unit="LBS/FT/SEC">6500.0</damping_coeff>
      <max_steer unit="DEG">0.0</max_steer>
      <brake_group>RIGHT</brake_group>
      <retractable>1</retractable>
    </contact>
  </ground_reactions>
  <propulsion>
    <engine file="generic_turbofan">
      <location unit="IN"><x>390.0</x><y>-55.0</y><z>10.0</z></location>
      <orient unit="DEG"><pitch>0.0</pitch><roll>0.0</roll><yaw>0.0</yaw></orient>
      <feed>0</feed>
      <thruster file="generic_direct">
        <location unit="IN"><x>430.0</x><y>-55.0</y><z>10.0</z></location>
        <orient unit="DEG"><pitch>0.0</pitch><roll>0.0</roll><yaw>0.0</yaw></orient>
      </thruster>
    </engine>
    <engine file="generic_turbofan">
      <location unit="IN"><x>390.0</x><y>55.0</y><z>10.0</z></location>
      <orient unit="DEG"><pitch>0.0</pitch><roll>0.0</roll><yaw>0.0</yaw></orient>
      <feed>1</feed>
      <thruster file="generic_direct">
        <location unit="IN"><x>430.0</x><y>55.0</y><z>10.0</z></location>
        <orient unit="DEG"><pitch>0.0</pitch><roll>0.0</roll><yaw>0.0</yaw></orient>
      </thruster>
    </engine>
    <tank type="FUEL" number="0">
      <location unit="IN"><x>300.0</x><y>-90.0</y><z>0.0</z></location>
      <capacity unit="LBS">3000.0</capacity>
      <contents unit="LBS">2000.0</contents>
    </tank>
    <tank type="FUEL" number="1">
      <location unit="IN"><x>300.0</x><y>90.0</y><z>0.0</z></location>
      <capacity unit="LBS">3000.0</capacity>
      <contents unit="LBS">2000.0</contents>
    </tank>
  </propulsion>
  <flight_control name="FCS">
    <channel name="Pitch">
      <summer name="Pitch Trim Sum"><input>fcs/elevator-cmd-norm</input><input>fcs/pitch-trim-cmd-norm</input><clipto><min>-1</min><max>1</max></clipto></summer>
      <aerosurface_scale name="Elevator Control"><input>fcs/pitch-trim-sum</input><range><min>-0.35</min><max>0.35</max></range><output>fcs/elevator-pos-rad</output></aerosurface_scale>
    </channel>
    <channel name="Roll">
      <aerosurface_scale name="Aileron Control"><input>fcs/aileron-cmd-norm</input><range><min>-0.35</min><max>0.35</max></range><output>fcs/left-aileron-pos-rad</output></aerosurface_scale>
    </channel>
    <channel name="Yaw">
      <aerosurface_scale name="Rudder Control"><input>fcs/rudder-cmd-norm</input><range><min>-0.40</min><max>0.40</max></range><output>fcs/rudder-pos-rad</output></aerosurface_scale>
    </channel>
    <channel name="Flaps">
      <kinematic name="Flaps Control"><input>fcs/flap-cmd-norm</input><traverse><setting><position>0.0</position><time>0.0</time></setting><setting><position>1.0</position><time>5.0</time></setting></traverse><output>fcs/flap-pos-norm</output></kinematic>
    </channel>
    <channel name="Gear">
      <kinematic name="Gear Control"><input>gear/gear-cmd-norm</input><traverse><setting><position>0.0</position><time>0.0</time></setting><setting><position>1.0</position><time>5.0</time></setting></traverse><output>gear/gear-pos-norm</output></kinematic>
    </channel>
    <channel name="Speedbrake">
      <kinematic name="Speedbrake Control"><input>fcs/speedbrake-cmd-norm</input><traverse><setting><position>0.0</position><time>0.0</time></setting><setting><position>1.0</position><time>1.0</time></setting></traverse><output>fcs/speedbrake-pos-norm</output></kinematic>
    </channel>
  </flight_control>
  <aerodynamics>
    <axis name="LIFT">
      <function name="aero/force/Lift_alpha">
        <product>
          <property>aero/qbar-psf</property><property>metrics/Sw-sqft</property>
          <table>
            <independentVar lookup="row">aero/alpha-rad</independentVar>
            <tableData>
              -0.30 -1.20
               0.00  0.22
               0.24  1.42
               0.30  1.30
               0.45  0.90
            </tableData>
          </table>
        </product>
      </function>
      <function name="aero/force/Lift_flap">
        <product><property>aero/qbar-psf</property><property>metrics/Sw-sqft</property><property>fcs/flap-pos-norm</property><value>0.45</value></product>
      </function>
      <function name="aero/force/Lift_speedbrake">
        <product><property>aero/qbar-psf</property><property>metrics/Sw-sqft</property><property>fcs/speedbrake-pos-norm</property><value>-0.15</value></product>
      </function>
    </axis>
    <axis name="DRAG">
      <function name="aero/force/Drag_basic">
        <product><property>aero/qbar-psf</property><property>metrics/Sw-sqft</property><value>0.022</value></product>
      </function>
      <function name="aero/force/Drag_induced">
        <product><property>aero/qbar-psf</property><property>metrics/Sw-sqft</property><property>aero/cl-squared</property><value>0.045</value></product>
      </function>
      <function name="aero/force/Drag_flap">
        <product><property>aero/qbar-psf</property><property>metrics/Sw-sqft</property><property>fcs/flap-pos-norm</property><value>0.055</value></product>
      </function>
      <function name="aero/force/Drag_gear">
        <product><property>aero/qbar-psf</property><property>metrics/Sw-sqft</property><property>gear/gear-pos-norm</property><value>0.020</value></product>
      </function>
      <function name="aero/force/Drag_speedbrake">
        <product><property>aero/qbar-psf</property><property>metrics/Sw-sqft</property><property>fcs/speedbrake-pos-norm</property><value>0.035</value></product>
      </function>
    </axis>
    <axis name="SIDE">
      <function name="aero/force/Side_beta">
        <product><property>aero/qbar-psf</property><property>metrics/Sw-sqft</property><property>aero/beta-rad</property><value>-0.60</value></product>
      </function>
    </axis>
    <axis name="PITCH">
      <function name="aero/moment/Pitch_alpha">
        <product><property>aero/qbar-psf</property><property>metrics/Sw-sqft</property><property>metrics/cbarw-ft</property><property>aero/alpha-rad</property><value>-0.90</value></product>
      </function>
      <function name="aero/moment/Pitch_damp">
        <product><property>aero/qbar-psf</property><property>metrics/Sw-sqft</property><property>metrics/cbarw-ft</property><property>aero/ci2vel</property><property>velocities/q-aero-rad_sec</property><value>-18.0</value></product>
      </function>
      <function name="aero/moment/Pitch_elevator">
        <product><property>aero/qbar-psf</property><property>metrics/Sw-sqft</property><property>metrics/cbarw-ft</property><property>fcs/elevator-pos-rad</property><value>-1.20</value></product>
      </function>
    </axis>
    <axis name="ROLL">
      <function name="aero/moment/Roll_beta">
        <product><property>aero/qbar-psf</property><property>metrics/Sw-sqft</property><property>metrics/bw-ft</property><property>aero/beta-rad</property><value>-0.08</value></product>
      </function>
      <function name="aero/moment/Roll_damp">
        <product><property>aero/qbar-psf</property><property>metrics/Sw-sqft</property><property>metrics/bw-ft</property><property>aero/bi2vel</property><property>velocities/p-aero-rad_sec</property><value>-0.45</value></product>
      </function>
      <function name="aero/moment/Roll_aileron">
        <product><property>aero/qbar-psf</property><property>metrics/Sw-sqft</property><property>metrics/bw-ft</property><property>fcs/left-aileron-pos-rad</property><value>0.16</value></product>
      </function>
    </axis>
    <axis name="YAW">
      <function name="aero/moment/Yaw_beta">
        <product><property>aero/qbar-psf</property><property>metrics/Sw-sqft</property><property>metrics/bw-ft</property><property>aero/beta-rad</property><value>0.12</value></product>
      </function>
      <function name="aero/moment/Yaw_damp">
        <product><property>aero/qbar-psf</property><property>metrics/Sw-sqft</property><property>metrics/bw-ft</property><property>aero/bi2vel</property><property>velocities/r-aero-rad_sec</property><value>-0.25</value></product>
      </function>
      <function name="aero/moment/Yaw_rudder">
        <product><property>aero/qbar-psf</property><property>metrics/Sw-sqft</property><property>metrics/bw-ft</property><property>fcs/rudder-pos-rad</property><value>-0.09</value></product>
      </function>
    </axis>
  </aerodynamics>
</fdm_config>
"#;

fn digest(bytes: &[u8]) -> Value {
    let mut h = Sha256::new();
    h.update(bytes);
    let hex: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
    json!({ "sha256": hex, "size_bytes": bytes.len() })
}

fn jet_card_json() -> Value {
    json!({
        "type_designator": "GJET",
        "reference_document": "Generic twin-turbofan synthetic test card",
        "rated_bhp": null,
        "tail_profile": null,
        "tolerances": {
            "stall_kt": 3.0,
            "climb_fpm": 500.0,
            "cruise_ktas": 15.0,
            "cruise_gph": 100.0,
            "cruise_pct_bhp": 10.0,
            "takeoff_pct": 25.0,
            "cruise_pph": 400.0,
            "landing_pct": 25.0,
            "descent_fpm": 600.0
        },
        "static_thrust": {
            "pressure_alt_ft": 0.0,
            "isa_dev_c": 0.0,
            "throttle_norm": 1.0,
            "min_thrust_lbf": 3500.0,
            "max_thrust_lbf": 4500.0,
            "per_engine": true,
            "min_n1_pct": 95.0,
            "max_n1_pct": 101.0
        },
        "stalls": [
            { "label": "Clean gear up", "flap_deg": 0.0, "flap_norm": 0.0, "bank_deg": 0.0, "gross_mass_kg": 7711.0, "target_kias": null, "target_kcas": 106.0, "gear_down": false },
            { "label": "Approach flap gear up", "flap_deg": 15.0, "flap_norm": 0.43, "bank_deg": 0.0, "gross_mass_kg": 7711.0, "target_kias": null, "target_kcas": 100.0, "gear_down": false },
            { "label": "Landing flap gear down", "flap_deg": 35.0, "flap_norm": 1.0, "bank_deg": 0.0, "gross_mass_kg": 7711.0, "target_kias": null, "target_kcas": 93.0, "gear_down": true }
        ],
        "climb_points": [
            { "pressure_alt_ft": 10000.0, "gross_mass_kg": 7711.0, "climb_kcas": 220.0, "target_kias": 220.0, "lean_best_power": false, "target_fpm": 3000.0, "climb_mach": 0.65, "target_n1_pct": 92.0 },
            { "pressure_alt_ft": 0.0, "gross_mass_kg": 7711.0, "climb_kcas": 125.0, "target_kias": 125.0, "lean_best_power": false, "target_fpm": 600.0, "flap_norm": 0.43, "gear_down": true, "engines_inoperative": 1, "isa_dev_c": 15.0, "target_gradient_pct": 2.4 }
        ],
        "cruise_points": [
            { "pressure_alt_ft": 35000.0, "gross_mass_kg": 7711.0, "target_rpm": null, "fixed_throttle": null, "target_pct_bhp": null, "target_ktas": 420.0, "target_gph": null, "target_mach": 0.72, "target_pph": 1500.0 },
            { "pressure_alt_ft": 41000.0, "gross_mass_kg": 7711.0, "target_rpm": null, "fixed_throttle": null, "target_pct_bhp": null, "target_ktas": 400.0, "target_gph": null, "target_n1_pct": 95.0, "target_mach": 0.75, "target_pph": 1400.0 }
        ],
        "takeoff_points": [
            { "label": "Part 25 35 ft dry SL ISA+15", "pressure_alt_ft": 0.0, "isa_dev_c": 15.0, "gross_mass_kg": 7711.0, "flap_norm": 0.43, "lift_off_kcas": 115.0, "obstacle_kcas": 122.0, "target_ground_roll_ft": 2500.0, "target_total_50ft_ft": 3200.0, "screen_ft": 35.0, "retract_gear_after_liftoff": true }
        ],
        "landing_points": [
            { "label": "Dry SL landing with speed brakes", "pressure_alt_ft": 0.0, "gross_mass_kg": 7711.0, "flap_norm": 1.0, "vref_kcas": 115.0, "screen_ft": 50.0, "brake_delay_s": 1.0, "use_speed_brakes": true, "target_total_ft": 3000.0 }
        ],
        "descent_points": [
            { "label": "Clean idle descent FL300", "pressure_alt_ft": 30000.0, "gross_mass_kg": 7711.0, "descent_kcas": 260.0, "descent_mach": 0.70, "throttle_norm": 0.0, "speed_brake_norm": 0.0, "target_fpm": 2500.0, "min_fpm_only": true },
            { "label": "Speed-brake idle descent FL300", "pressure_alt_ft": 30000.0, "gross_mass_kg": 7711.0, "descent_kcas": 260.0, "descent_mach": 0.70, "throttle_norm": 0.0, "speed_brake_norm": 1.0, "target_fpm": 4000.0, "min_fpm_only": true }
        ],
        "empirical_segments": []
    })
}

fn build_generic_jet_package(card: &Value) -> Result<LoadedSyspack, Box<dyn std::error::Error>> {
    let mut assets = BTreeMap::new();
    let card_bytes = serde_json::to_vec_pretty(card)?;
    assets.insert(
        "fdm/generic_twin_jet.xml".to_owned(),
        AIRCRAFT_XML.as_bytes().to_vec(),
    );
    assets.insert(
        "fdm/engines/generic_turbofan.xml".to_owned(),
        TURBINE_XML.as_bytes().to_vec(),
    );
    assets.insert(
        "fdm/engines/generic_direct.xml".to_owned(),
        THRUSTER_XML.as_bytes().to_vec(),
    );
    assets.insert(CALIBRATION_SUITE_ASSET.to_owned(), card_bytes);
    let mut manifest_assets = serde_json::Map::new();
    for (k, v) in &assets {
        manifest_assets.insert(k.clone(), digest(v));
    }
    let manifest = json!({
        "schema_version": 3,
        "id": "generic-twin-jet",
        "name": "Generic Twin Turbofan",
        "version": "1.0.0",
        "kind": "FixedWing",
        "assets": manifest_assets,
        "components": [{
            "key": "airframe",
            "name": "Airframe",
            "parent": null,
            "translation_m": [0.0, 0.0, 0.0],
            "dry_mass_kg": 4989.5,
            "dry_inertia_body": [[16270.0, 0.0, -2034.0], [0.0, 43386.0, 0.0], [-2034.0, 0.0, 54233.0]],
            "initial_fluid_mass_kg": 1814.4,
            "initial_payload_mass_kg": 907.2,
            "attached": true,
            "thermal_capacity_j_k": 0.0,
            "nominal_power_w": 0.0
        }],
        "dynamics": {
            "JsbsimXml": {
                "aircraft_dir": "aircraft",
                "model_name": "generic_twin_jet",
                "entry_asset": "fdm/generic_twin_jet.xml",
                "virtual_path": "aircraft/generic_twin_jet/generic_twin_jet.xml",
                "additional_assets": [
                    ["fdm/engines/generic_turbofan.xml", "aircraft/generic_twin_jet/engines/generic_turbofan.xml"],
                    ["fdm/engines/generic_direct.xml", "aircraft/generic_twin_jet/engines/generic_direct.xml"]
                ]
            }
        },
        "devices": []
    });
    let source = MemoryPackageSource::new(manifest.to_string().into_bytes(), assets);
    Ok(LoadedSyspack::load(&source)?)
}

#[test]
fn generic_twin_turbofan_card_runs_every_jet_regime_and_fails_closed()
-> Result<(), Box<dyn std::error::Error>> {
    let card = jet_card_json();
    let package = build_generic_jet_package(&card)?;
    let report = evaluate_package(&package)?;
    let md = report.to_markdown();
    assert!(md.contains("## Static Thrust Runup"), "{md}");
    assert!(md.contains("## Landing Distance"), "{md}");
    assert!(md.contains("## Steady Descent Rate"), "{md}");
    assert!(report.static_thrust.is_some());
    assert_eq!(report.stalls.len(), 3);
    assert!(report.stalls[2].sim_kcas < report.stalls[0].sim_kcas);
    assert_eq!(report.climbs.len(), 2);
    assert_eq!(report.cruises.len(), 2);
    assert!(
        report
            .cruises
            .iter()
            .all(|c| c.sim_pph.is_some() && c.sim_n1_pct.is_some())
    );
    assert_eq!(report.takeoffs.len(), 1);
    assert!((report.takeoffs[0].screen_ft - 35.0).abs() < 1e-6);
    assert_eq!(report.landings.len(), 1);
    assert_eq!(report.descents.len(), 2);
    assert!(
        report.descents[1].sim_fpm > report.descents[0].sim_fpm,
        "speed brakes must increase sink rate: clean={} sb={}",
        report.descents[0].sim_fpm,
        report.descents[1].sim_fpm
    );

    // Perturbing a target must make evaluate_package_against fail closed.
    let mut bad: CalibrationSuite = serde_json::from_value(card)?;
    bad.landing_points[0].target_total_ft = 100.0;
    let bad_report = evaluate_package_against(&package, &bad)?;
    assert!(!bad_report.all_passed);
    assert!(!bad_report.landings[0].passed);
    Ok(())
}

#[test]
fn invalid_jet_benchmarks_are_rejected_by_validation() {
    let mut card = jet_card_json();
    card["static_thrust"]["min_thrust_lbf"] = json!(5000.0);
    card["static_thrust"]["max_thrust_lbf"] = json!(4000.0);
    assert!(CalibrationSuite::from_json_bytes(&serde_json::to_vec(&card).unwrap()).is_err());

    let mut card = jet_card_json();
    card["landing_points"][0]["screen_ft"] = json!(0.0);
    assert!(CalibrationSuite::from_json_bytes(&serde_json::to_vec(&card).unwrap()).is_err());

    let mut card = jet_card_json();
    card["descent_points"][0]["speed_brake_norm"] = json!(1.5);
    assert!(CalibrationSuite::from_json_bytes(&serde_json::to_vec(&card).unwrap()).is_err());
}
