use jsbsim::MemoryResolver;

use super::*;

mod selector;

fn turbine_engine(name: &str, y: i32, feed: u32) -> String {
    format!(
        r#"    <engine>
      <feed>{feed}</feed>
      <turbine_engine name="{name}">
        <milthrust>2500</milthrust><bypassratio>3.0</bypassratio><tsfc>0.55</tsfc>
        <idlen1>28</idlen1><idlen2>60</idlen2><maxn1>100</maxn1><maxn2>100</maxn2>
        <ignitionn1>12</ignitionn1><ignitionn2>30</ignitionn2>
        <n1spinup>6.0</n1spinup><n2spinup>10.0</n2spinup>
        <n1startrate>8.0</n1startrate><n2startrate>10.0</n2startrate>
        <n1spindown>2.0</n1spindown><n2spindown>2.0</n2spindown>
        <function name="IdleThrust"><value>0.05</value></function>
        <function name="MilThrust"><value>1.0</value></function>
      </turbine_engine>
      <thruster>
        <location unit="IN"><x>40</x><y>{y}</y><z>0</z></location>
        <nozzle name="{name}_nozzle"><area unit="FT2">0.5</area></nozzle>
      </thruster>
    </engine>"#
    )
}

fn gear_contact(
    name: &str,
    x: i32,
    y: i32,
    brake: &str,
    spring: u32,
    damp: u32,
    steer: u32,
) -> String {
    format!(
        r#"    <contact type="BOGEY" name="{name}">
      <location unit="IN"><x>{x}</x><y>{y}</y><z>-48</z></location>
      <static_friction>0.8</static_friction><dynamic_friction>0.5</dynamic_friction>
      <rolling_friction>0.02</rolling_friction>
      <spring_coeff unit="LBS/FT">{spring}</spring_coeff><damping_coeff unit="LBS/FT/SEC">{damp}</damping_coeff>
      <max_steer unit="DEG">{steer}</max_steer><brake_group>{brake}</brake_group><retractable>0</retractable>
    </contact>"#
    )
}

fn twin_turbine_xml() -> String {
    let left = turbine_engine("left_fan", -30, 0);
    let right = turbine_engine("right_fan", 30, 1);
    let nose = gear_contact("NOSE", -100, 0, "NONE", 5000, 1500, 10);
    let main_l = gear_contact("LEFT_MAIN", 20, -60, "LEFT", 8000, 2000, 0);
    let main_r = gear_contact("RIGHT_MAIN", 20, 60, "RIGHT", 8000, 2000, 0);
    format!(
        r#"<?xml version="1.0"?>
<fdm_config name="twin_turbine" version="2.0" release="ALPHA">
  <fileheader><description>Minimal twin-turbine test aircraft</description></fileheader>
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
    <tank type="FUEL">
      <location unit="IN"><x>0</x><y>-40</y><z>0</z></location>
      <capacity unit="LBS">1000</capacity><contents unit="LBS">1000</contents><density unit="LBS/GAL">6.7</density>
    </tank>
    <tank type="FUEL">
      <location unit="IN"><x>0</x><y>40</y><z>0</z></location>
      <capacity unit="LBS">1000</capacity><contents unit="LBS">1000</contents><density unit="LBS/GAL">6.7</density>
    </tank>
{left}
{right}
  </propulsion>
  <flight_control name="simple">
    <channel name="Pitch">
      <summer name="Pitch Trim Sum">
        <input>fcs/elevator-cmd-norm</input><input>fcs/pitch-trim-cmd-norm</input>
        <clipto><min>-1</min><max>1</max></clipto>
      </summer>
      <aerosurface_scale name="Elevator Control">
        <input>fcs/pitch-trim-sum</input><range><min>-0.35</min><max>0.35</max></range>
        <output>fcs/elevator-pos-rad</output>
      </aerosurface_scale>
    </channel>
    <channel name="Roll">
      <aerosurface_scale name="Left Aileron Control">
        <input>fcs/aileron-cmd-norm</input><range><min>-0.35</min><max>0.35</max></range>
        <output>fcs/left-aileron-pos-rad</output>
      </aerosurface_scale>
    </channel>
    <channel name="Yaw">
      <aerosurface_scale name="Rudder Control">
        <input>fcs/rudder-cmd-norm</input><range><min>-0.35</min><max>0.35</max></range>
        <output>fcs/rudder-pos-rad</output>
      </aerosurface_scale>
    </channel>
  </flight_control>
  <aerodynamics>
    <axis name="LIFT"><function name="aero/coefficient/CLalpha"><product>
      <property>aero/qbar-psf</property><property>metrics/Sw-sqft</property>
      <property>aero/alpha-rad</property><value>4.5</value>
    </product></function></axis>
    <axis name="DRAG"><function name="aero/coefficient/CD0"><product>
      <property>aero/qbar-psf</property><property>metrics/Sw-sqft</property><value>0.03</value>
    </product></function></axis>
  </aerodynamics>
</fdm_config>
"#
    )
}

const TWIN_ELECTRIC_XML: &str = r#"<?xml version="1.0"?>
<fdm_config name="twin_electric" version="2.0" release="ALPHA">
  <fileheader><description>Minimal twin-electric test aircraft</description></fileheader>
  <metrics>
    <wingarea unit="FT2">100</wingarea><wingspan unit="FT">30</wingspan><chord unit="FT">3.3</chord>
    <location name="AERORP" unit="IN"><x>0</x><y>0</y><z>0</z></location>
  </metrics>
  <mass_balance>
    <ixx unit="SLUG*FT2">500</ixx><iyy unit="SLUG*FT2">600</iyy><izz unit="SLUG*FT2">900</izz>
    <emptywt unit="LBS">1200</emptywt>
    <location name="CG" unit="IN"><x>0</x><y>0</y><z>0</z></location>
  </mass_balance>
  <ground_reactions/>
  <propulsion>
    <engine>
      <electric_engine name="left_motor"><power unit="WATTS">7457</power></electric_engine>
      <thruster><location unit="IN"><x>20</x><y>-20</y><z>0</z></location><direct name="left_direct"/></thruster>
    </engine>
    <engine>
      <electric_engine name="right_motor"><power unit="WATTS">7457</power></electric_engine>
      <thruster><location unit="IN"><x>20</x><y>20</y><z>0</z></location><direct name="right_direct"/></thruster>
    </engine>
  </propulsion>
  <flight_control name="simple"/>
  <aerodynamics/>
</fdm_config>
"#;

fn resolver() -> MemoryResolver {
    let mut files = MemoryResolver::new();
    files.insert("aircraft/twin_turbine/twin_turbine.xml", twin_turbine_xml());
    files.insert(
        "aircraft/twin_electric/twin_electric.xml",
        TWIN_ELECTRIC_XML,
    );
    files
}

fn twin_turbine(engine_start: EngineStartMode, speed_m_s: f64, height_m: f64) -> JsbsimFdmBlock {
    let files = resolver();
    let cfg = JsbsimFdmConfig {
        resolver: &files,
        aircraft_path: JSBSIM_AIRCRAFT_PATH,
        model: "twin_turbine",
        period: JSBSIM_DEFAULT_PERIOD,
        initial: Geodetic::from_degrees(39.1, -75.6, height_m),
        heading_rad: 0.0,
        speed_m_s,
        alpha_rad: 0.0,
        engine_start,
    };
    if speed_m_s == 0.0 {
        JsbsimFdmBlock::new_on_terrain(&cfg, 0.0).unwrap()
    } else {
        JsbsimFdmBlock::new(&cfg).unwrap()
    }
}

fn twin_electric() -> JsbsimFdmBlock {
    let files = resolver();
    JsbsimFdmBlock::new(&JsbsimFdmConfig {
        resolver: &files,
        aircraft_path: JSBSIM_AIRCRAFT_PATH,
        model: "twin_electric",
        period: JSBSIM_DEFAULT_PERIOD,
        initial: start(),
        heading_rad: 0.0,
        speed_m_s: 30.0,
        alpha_rad: 0.0,
        engine_start: EngineStartMode::Running,
    })
    .unwrap()
}

fn idle() -> ControlInputs {
    ControlInputs::default()
}

#[test]
fn twin_turbine_counts_both_engines_and_reads_n1_n2_apart() {
    let mut block = twin_turbine(EngineStartMode::Running, 100.0, 1_000.0);
    assert_eq!(block.articulation().gauges.engine_count, 2);
    assert_eq!(block.engine_statuses().len(), 2);
    assert!(block.engine_status_for(0).is_some());
    assert!(block.engine_status_for(1).is_some());
    assert!(block.engine_status_for(2).is_none());

    block.set_system_controls(SystemControls {
        throttle_split: Some([0.2, 0.9]),
        ..SystemControls::running_defaults()
    });
    run(&mut block, 360, idle());

    let gauges = block.articulation().gauges;
    let e0 = gauges.engines[0];
    let e1 = gauges.engines[1];
    assert!(e0.running && e1.running);
    assert!(
        e1.n1_pct > e0.n1_pct + 20.0,
        "n1: {} vs {}",
        e0.n1_pct,
        e1.n1_pct
    );
    assert!(
        e1.n2_pct > e0.n2_pct + 15.0,
        "n2: {} vs {}",
        e0.n2_pct,
        e1.n2_pct
    );
    assert!(e1.fuel_flow_gph > e0.fuel_flow_gph * 1.5);
    assert!(!gauges.engines[2].running && gauges.engines[2].n1_pct == 0.0);
    assert!(!gauges.engines[3].running && gauges.engines[3].n2_pct == 0.0);
    assert_eq!(block.engine_status().running, e0.running);
    assert!(block.engine_status_for(1).unwrap().running);
}

#[test]
fn twin_electric_counts_both_engines() {
    let block = twin_electric();
    assert_eq!(block.articulation().gauges.engine_count, 2);
    assert_eq!(block.engine_statuses().len(), 2);
    assert!(block.engine_status_for(0).is_some());
    assert!(block.engine_status_for(1).is_some());
    assert!(block.engine_status_for(2).is_none());
}

#[test]
fn one_turbine_starts_alone_while_the_other_stays_off() {
    let mut block = twin_turbine(EngineStartMode::ColdAndDark, 0.0, 1.2192);
    // Spin up engine 1 only while both fuel cutoffs remain closed.
    block.set_system_controls(SystemControls {
        starter_engines: Some([false, true, false, false]),
        fuel_cutoff_engines: Some([true, true, false, false]),
        ..SystemControls::cold_and_dark()
    });
    run(&mut block, 240, idle());
    let spun = block.articulation().gauges;
    // FGTurbine allows tiny windmilling (qbar / 15) from residual motion on the gear.
    assert!(
        spun.engines[0].n2_pct < 0.1,
        "n2={}",
        spun.engines[0].n2_pct
    );
    assert!(!spun.engines[0].running);
    assert!(
        spun.engines[1].n2_pct > 15.0,
        "n2={}",
        spun.engines[1].n2_pct
    );
    assert!(!spun.engines[1].running);

    // Open fuel on engine 1 only to light and accelerate to idle.
    block.set_system_controls(SystemControls {
        starter_engines: Some([false, true, false, false]),
        fuel_cutoff_engines: Some([true, false, false, false]),
        ..SystemControls::cold_and_dark()
    });
    run(&mut block, 600, idle());

    // Release starter; engine 1 must stay running while engine 0 stays off.
    block.set_system_controls(SystemControls {
        starter_engines: Some([false, false, false, false]),
        fuel_cutoff_engines: Some([true, false, false, false]),
        ..SystemControls::cold_and_dark()
    });
    run(&mut block, 120, idle());

    let gauges = block.articulation().gauges;
    let statuses = block.engine_statuses();
    assert!(!statuses[0].running && !gauges.engines[0].running);
    assert!(
        gauges.engines[0].n1_pct < 0.1,
        "n1={}",
        gauges.engines[0].n1_pct
    );
    assert!(
        gauges.engines[0].n2_pct < 0.1,
        "n2={}",
        gauges.engines[0].n2_pct
    );
    assert_eq!(gauges.engines[0].fuel_flow_gph, 0.0);
    assert!(statuses[1].running && gauges.engines[1].running);
    assert!(gauges.engines[1].n1_pct >= 28.0);
    assert!(gauges.engines[1].n2_pct >= 60.0);
    assert!(gauges.engines[1].fuel_flow_gph > 0.0);
}

#[test]
fn cutting_one_turbine_leaves_the_other_running() {
    let mut block = twin_turbine(EngineStartMode::Running, 100.0, 1_000.0);
    block.set_system_controls(SystemControls {
        fuel_cutoff_engines: Some([true, false, false, false]),
        ..SystemControls::running_defaults()
    });
    run(
        &mut block,
        240,
        ControlInputs {
            throttle: 0.5,
            ..idle()
        },
    );

    let gauges = block.articulation().gauges;
    assert!(!block.engine_status().running);
    assert!(!gauges.engines[0].running);
    assert_eq!(gauges.engines[0].fuel_flow_gph, 0.0);
    assert!(block.engine_status_for(1).unwrap().running);
    assert!(gauges.engines[1].running);
    assert!(gauges.engines[1].fuel_flow_gph > 0.0);
}

#[test]
fn snapshot_and_restore_mid_start_replays_bit_for_bit() {
    let mut block = twin_turbine(EngineStartMode::ColdAndDark, 0.0, 1.2192);
    block.set_system_controls(SystemControls {
        starter_engines: Some([true, false, false, false]),
        fuel_cutoff_engines: Some([true, true, false, false]),
        ..SystemControls::cold_and_dark()
    });
    run(&mut block, 240, idle());

    block.set_system_controls(SystemControls {
        starter_engines: Some([true, false, false, false]),
        fuel_cutoff_engines: Some([false, true, false, false]),
        ..SystemControls::cold_and_dark()
    });
    run(&mut block, 120, idle());
    let mid_start = block.snapshot();

    let finish_start = |blk: &mut JsbsimFdmBlock| {
        run(blk, 480, idle());
        blk.set_system_controls(SystemControls {
            starter_engines: Some([false, false, false, false]),
            fuel_cutoff_engines: Some([false, true, false, false]),
            ..SystemControls::cold_and_dark()
        });
        run(blk, 120, idle());
        (
            bits(&blk.output()),
            blk.engine_statuses().to_vec(),
            blk.articulation(),
            blk.snapshot(),
        )
    };
    let first = finish_start(&mut block);
    assert!(first.1[0].running && !first.1[1].running);

    block.restore(&mid_start);
    let second = finish_start(&mut block);
    assert_eq!(first, second);
}

#[test]
fn wired_properties_override_per_engine_system_controls() {
    let mut block = twin_turbine(EngineStartMode::Running, 100.0, 1_000.0);
    block
        .wire(
            &[
                "propulsion/engine[0]/set-running".to_owned(),
                "propulsion/engine[1]/set-running".to_owned(),
            ],
            &[
                "propulsion/active_engine".to_owned(),
                "propulsion/cutoff_cmd".to_owned(),
            ],
        )
        .unwrap();

    // Hold engine 1 cut off via wired properties while SystemControls asks both to run.
    block.hold_wired(&[Some(1.0), Some(1.0)]).unwrap();
    run(
        &mut block,
        10,
        ControlInputs {
            throttle: 0.5,
            ..idle()
        },
    );
    assert_eq!(block.wired()[0], 1.0);
    assert_eq!(block.wired()[1], 0.0);

    // Release wired hold: SystemControls resets active_engine to -1 and clears cutoff.
    block.hold_wired(&[None, None]).unwrap();
    run(
        &mut block,
        10,
        ControlInputs {
            throttle: 0.5,
            ..idle()
        },
    );
    assert_eq!(block.wired()[0], 1.0);
    assert_eq!(block.wired()[1], 1.0);
}

#[test]
fn single_engine_piston_keeps_mirrored_second_gauge_and_exact_count() {
    let block = c172(0.0);
    let gauges = block.articulation().gauges;
    assert_eq!(gauges.engine_count, 1);
    assert_eq!(block.engine_statuses().len(), 1);
    assert_eq!(block.engine_status_for(0), Some(block.engine_status()));
    assert!(block.engine_status_for(1).is_none());
    assert!(gauges.engines[0].running);
    assert_eq!(gauges.engines[1].rpm, gauges.engines[0].rpm);
    assert_eq!(gauges.engines[1].fuel_flow_gph, 0.0);
    assert_eq!(gauges.engines[0].n2_pct, 0.0);
}

#[test]
fn default_system_controls_match_broadcast_bit_for_bit() {
    let mut implicit = twin_turbine(EngineStartMode::Running, 100.0, 1_000.0);
    let mut explicit = twin_turbine(EngineStartMode::Running, 100.0, 1_000.0);
    explicit.set_system_controls(SystemControls {
        starter_engines: Some([false; MAX_ENGINES]),
        fuel_cutoff_engines: Some([false; MAX_ENGINES]),
        ..SystemControls::running_defaults()
    });
    let input = ControlInputs {
        throttle: 0.6,
        ..idle()
    };
    run(&mut implicit, 120, input);
    run(&mut explicit, 120, input);
    assert_eq!(bits(&implicit.output()), bits(&explicit.output()));
    assert_eq!(implicit.engine_statuses(), explicit.engine_statuses());
    assert_eq!(implicit.articulation(), explicit.articulation());
}
