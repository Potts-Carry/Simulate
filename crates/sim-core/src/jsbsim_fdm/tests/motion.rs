use std::f64::consts::FRAC_PI_2;

use jsbsim::MemoryResolver;

use super::*;

fn gear_contact(name: &str, x: i32, y: i32, brake: &str) -> String {
    format!(
        r#"    <contact type="BOGEY" name="{name}">
      <location unit="IN"><x>{x}</x><y>{y}</y><z>-48</z></location>
      <static_friction>0.8</static_friction><dynamic_friction>0.5</dynamic_friction>
      <rolling_friction>0.02</rolling_friction>
      <spring_coeff unit="LBS/FT">6000</spring_coeff><damping_coeff unit="LBS/FT/SEC">1800</damping_coeff>
      <max_steer unit="DEG">10</max_steer><brake_group>{brake}</brake_group><retractable>1</retractable>
    </contact>"#
    )
}

fn turbine_engine(name: &str, y: i32, feed: u32) -> String {
    format!(
        r#"    <engine>
      <feed>{feed}</feed>
      <turbine_engine name="{name}">
        <milthrust>2500</milthrust><bypassratio>3.0</bypassratio><tsfc>0.55</tsfc>
        <idlen1>28</idlen1><idlen2>60</idlen2><maxn1>100</maxn1><maxn2>100</maxn2>
        <function name="IdleThrust"><value>0.05</value></function>
        <function name="MilThrust"><value>1.0</value></function>
      </turbine_engine>
      <thruster>
        <location unit="IN"><x>40</x><y>{y}</y><z>0</z></location>
        <direct name="{name}_direct"/>
      </thruster>
    </engine>"#
    )
}

fn motion_aircraft_xml(extra_props: &str) -> String {
    let nose = gear_contact("NOSE", -100, 0, "NONE");
    let main_l = gear_contact("LEFT_MAIN", 20, -60, "LEFT");
    let main_r = gear_contact("RIGHT_MAIN", 20, 60, "RIGHT");
    let eng_l = turbine_engine("left_fan", -30, 0);
    let eng_r = turbine_engine("right_fan", 30, 1);
    format!(
        r#"<?xml version="1.0"?>
<fdm_config name="motion_twin" version="2.0" release="ALPHA">
  <fileheader><description>Minimal retractable twin-turbine test aircraft</description></fileheader>
  <metrics>
    <wingarea unit="FT2">200</wingarea><wingspan unit="FT">40</wingspan><chord unit="FT">5</chord>
    <location name="AERORP" unit="IN"><x>0</x><y>0</y><z>0</z></location>
  </metrics>
  <mass_balance>
    <ixx unit="SLUG*FT2">4000</ixx><iyy unit="SLUG*FT2">6000</iyy><izz unit="SLUG*FT2">9000</izz>
    <emptywt unit="LBS">5000</emptywt>
    <location name="CG" unit="IN"><x>0</x><y>0</y><z>0</z></location>
  </mass_balance>
  <ground_reactions>
{nose}
{main_l}
{main_r}
  </ground_reactions>
  <propulsion>
    <tank type="FUEL"><location unit="IN"><x>0</x><y>-40</y><z>0</z></location><capacity unit="LBS">1000</capacity><contents unit="LBS">1000</contents><density unit="LBS/GAL">6.7</density></tank>
    <tank type="FUEL"><location unit="IN"><x>0</x><y>40</y><z>0</z></location><capacity unit="LBS">1000</capacity><contents unit="LBS">1000</contents><density unit="LBS/GAL">6.7</density></tank>
{eng_l}
{eng_r}
  </propulsion>
  <flight_control name="motion_fcs">
    <property value="0">fcs/parking-brake-cmd-norm</property>
    <property value="0">fcs/tailplane-pos-rad</property>
    <property value="0">systems/door[0]/pos-norm</property>
    <property value="0">systems/door[1]/pos-norm</property>
    <property value="0">systems/door[2]/pos-norm</property>
    <property value="0">systems/door[3]/pos-norm</property>
{extra_props}
  </flight_control>
  <aerodynamics/>
</fdm_config>
"#
    )
}

fn motion_block_with_props(engine_start: EngineStartMode, extra_props: &str) -> JsbsimFdmBlock {
    let mut files = MemoryResolver::new();
    files.insert(
        "aircraft/motion_twin/motion_twin.xml",
        motion_aircraft_xml(extra_props),
    );
    JsbsimFdmBlock::new(&JsbsimFdmConfig {
        resolver: &files,
        aircraft_path: JSBSIM_AIRCRAFT_PATH,
        model: "motion_twin",
        period: JSBSIM_DEFAULT_PERIOD,
        initial: start(),
        heading_rad: 0.0,
        speed_m_s: 80.0,
        alpha_rad: 0.0,
        engine_start,
    })
    .unwrap()
}

fn motion_block(engine_start: EngineStartMode) -> JsbsimFdmBlock {
    motion_block_with_props(engine_start, "")
}

#[test]
fn per_leg_gear_positions_report_apart_only_while_uniform_gear_stays_down() {
    let mut block = motion_block(EngineStartMode::Running);
    block
        .wire(
            &[],
            &[
                "gear/unit[0]/pos-norm".to_owned(),
                "gear/unit[1]/pos-norm".to_owned(),
                "gear/unit[2]/pos-norm".to_owned(),
            ],
        )
        .unwrap();

    // All legs down: per-leg override stays None and mirrors gear_pos_norm.
    run(&mut block, 2, cruise());
    assert_eq!(block.articulation().gear_leg_pos_norm, None);
    assert_eq!(block.articulation().gear_leg_pos(0), 1.0);
    assert_eq!(block.articulation().gear_leg_pos(1), 1.0);
    assert_eq!(block.articulation().gear_leg_pos(2), 1.0);

    // Move legs independently while gear/gear-pos-norm stays at 1.0.
    block
        .hold_wired(&[Some(0.0), Some(0.4), Some(0.9)])
        .unwrap();
    run(&mut block, 2, cruise());
    let art = block.articulation();
    assert_eq!(art.gear_pos_norm, 1.0);
    assert_eq!(art.gear_leg_pos_norm, Some([0.0, 0.4, 0.9]));
    assert_eq!(art.gear_leg_pos(0), 0.0);
    assert_eq!(art.gear_leg_pos(1), 0.4);
    assert_eq!(art.gear_leg_pos(2), 0.9);
    assert_eq!(art.gear_leg_pos(3), 1.0);

    // Uniform retraction takes precedence over per-leg positions.
    block.set_system_controls(SystemControls {
        gear_down: false,
        ..SystemControls::running_defaults()
    });
    run(&mut block, 120, cruise());
    let retracted = block.articulation();
    assert!(retracted.gear_pos_norm < 0.9);
    assert_eq!(retracted.gear_leg_pos_norm, None);
    assert_eq!(retracted.gear_leg_pos(0), retracted.gear_pos_norm);
}

#[test]
fn generic_channels_read_speed_brake_tailplane_reversers_doors_brakes_and_flap_handle() {
    let mut block = motion_block(EngineStartMode::Running);
    block
        .wire(
            &[],
            &[
                "fcs/speedbrake-pos-norm".to_owned(),
                "fcs/tailplane-pos-rad".to_owned(),
                "propulsion/engine[0]/reverser-angle-rad".to_owned(),
                "propulsion/engine[1]/reverser-angle-rad".to_owned(),
                "systems/door[0]/pos-norm".to_owned(),
                "systems/door[2]/pos-norm".to_owned(),
                "fcs/parking-brake-cmd-norm".to_owned(),
            ],
        )
        .unwrap();
    block
        .hold_wired(&[
            Some(0.65),
            Some(-0.03),
            Some(FRAC_PI_2),
            Some(std::f64::consts::PI),
            Some(1.0),
            Some(0.25),
            Some(1.0),
        ])
        .unwrap();
    block.set_system_controls(SystemControls {
        flaps_norm: 0.42,
        wheel_brake_norm: 0.7,
        ..SystemControls::running_defaults()
    });
    run(&mut block, 2, cruise());
    let art = block.articulation();
    assert!((art.speed_brake_norm - 0.65).abs() < 1e-12);
    assert!((art.tailplane_rad - (-0.03)).abs() < 1e-12);
    assert!((art.reverser_for(0) - 0.5).abs() < 1e-12);
    assert!((art.reverser_for(1) - 1.0).abs() < 1e-12);
    assert_eq!(art.reverser_for(2), 0.0);
    assert_eq!(art.door(0), 1.0);
    assert_eq!(art.door(1), 0.0);
    assert!((art.door(2) - 0.25).abs() < 1e-12);
    assert_eq!(art.door(8), 0.0);
    assert!((art.cockpit.brake_norm[0] - 0.7).abs() < 1e-12);
    assert!((art.cockpit.brake_norm[1] - 0.7).abs() < 1e-12);
    assert_eq!(art.cockpit.parking_brake_norm, 1.0);
    assert!((art.cockpit.flap_handle_norm - 0.42).abs() < 1e-12);
}

#[test]
fn fan_phase_integrates_from_n1_and_replays_bit_for_bit() {
    let mut off = motion_block(EngineStartMode::ColdAndDark);
    run(&mut off, 60, ControlInputs::default());
    assert!(off.articulation().fan_phase_for(0) < 0.1);

    let mut running = motion_block(EngineStartMode::Running);
    running.set_system_controls(SystemControls {
        throttle_split: Some([0.1, 1.0]),
        ..SystemControls::running_defaults()
    });
    run(&mut running, 60, ControlInputs::default());
    let snap = running.snapshot();
    run(&mut running, 60, ControlInputs::default());
    let first = running.articulation().fan_phase_rad;
    assert_ne!(first[0], first[1]);
    assert_ne!(first[1], snap.articulation.fan_phase_rad[1]);

    running.restore(&snap);
    run(&mut running, 60, ControlInputs::default());
    assert_eq!(
        running.articulation().fan_phase_rad.map(f64::to_bits),
        first.map(f64::to_bits)
    );
}

#[test]
fn existing_piston_aircraft_keeps_neutral_defaults_for_new_channels() {
    let mut block = c172(0.0);
    run(&mut block, 10, cruise());
    let art = block.articulation();
    assert_eq!(art.gear_leg_pos_norm, None);
    assert_eq!(
        [
            art.gear_leg_pos(0),
            art.gear_leg_pos(1),
            art.gear_leg_pos(2)
        ],
        [1.0; 3]
    );
    assert_eq!(art.speed_brake_norm, 0.0);
    assert_eq!(art.tailplane_rad, 0.0);
    assert_eq!(
        art.reverser_norm,
        [0.0; crate::instrument_panel::MAX_ENGINES]
    );
    assert_eq!(
        art.fan_phase_rad,
        [0.0; crate::instrument_panel::MAX_ENGINES]
    );
    assert_eq!(art.doors_norm, [0.0; crate::airframe::MAX_DOORS]);
}

#[test]
fn reverser_uses_normalized_position_property_when_provided() {
    let mut block = motion_block_with_props(
        EngineStartMode::Running,
        r#"    <property value="0">systems/reverser[0]/pos-norm</property>
    <property value="0">propulsion/engine[1]/reverser-pos-norm</property>"#,
    );
    let partial_angle = (-0.35_f64).acos();
    block
        .wire(
            &[],
            &[
                "propulsion/engine[0]/reverser-angle-rad".to_owned(),
                "propulsion/engine[1]/reverser-angle-rad".to_owned(),
                "systems/reverser[0]/pos-norm".to_owned(),
                "propulsion/engine[1]/reverser-pos-norm".to_owned(),
            ],
        )
        .unwrap();
    block
        .hold_wired(&[
            Some(partial_angle),
            Some(partial_angle),
            Some(1.0),
            Some(0.5),
        ])
        .unwrap();
    run(&mut block, 2, cruise());
    let art = block.articulation();
    assert!((art.reverser_for(0) - 1.0).abs() < 1e-12);
    assert!((art.reverser_for(1) - 0.5).abs() < 1e-12);
}

#[test]
fn reverser_scales_angle_by_declared_max_angle_before_pi_fallback() {
    let full_angle = (-0.35_f64).acos();
    let props = format!(
        r#"    <property value="{full_angle}">propulsion/reverser-max-angle-rad</property>
    <property value="2.0">propulsion/engine[1]/reverser-max-angle-rad</property>"#
    );
    let mut block = motion_block_with_props(EngineStartMode::Running, &props);
    block
        .wire(
            &[],
            &[
                "propulsion/engine[0]/reverser-angle-rad".to_owned(),
                "propulsion/engine[1]/reverser-angle-rad".to_owned(),
            ],
        )
        .unwrap();
    block
        .hold_wired(&[Some(full_angle), Some(1.0)])
        .unwrap();
    run(&mut block, 2, cruise());
    let art = block.articulation();
    assert!((art.reverser_for(0) - 1.0).abs() < 1e-12);
    assert!((art.reverser_for(1) - 0.5).abs() < 1e-12);
}
