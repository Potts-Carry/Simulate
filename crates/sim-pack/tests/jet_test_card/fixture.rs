pub(super) const THRUSTER_XML: &str = r#"<?xml version="1.0"?>
<direct name="generic_direct"/>
"#;

pub(super) const TURBINE_XML: &str = r#"<?xml version="1.0"?>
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

pub(super) const AIRCRAFT_XML: &str = r#"<?xml version="1.0"?>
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
