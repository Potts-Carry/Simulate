# wp3d-orion: provenance

Instrument and artwork sources for the NOAA Lockheed WP-3D Orion (`N43RF` "Miss Piggy" / `N42RF` "Kermit") flight deck and scientific mission cabin. Every `instruments.json` id and every `artwork.json` `fixed` key appears once below.

## Sources

- **NASA 548-HDBK-0001** (*NASA P-3B Orion Airborne Laboratory Experimenter Handbook*, Aug 2010, public domain): baseline Lockheed Model 185/285 flight deck layout, Allison T56-A-14 operating limits, stall speeds, and cabin workstation layout.
  <https://airbornescience.nasa.gov/sites/default/files/P-3B%20Experimenter%20Handbook%20548-HDBK-0001.pdf>
- **NOAA OMAO WP-3D Orion Aircraft Fact Sheet** (public domain): WP-3D mission systems, Allison T56-A-14 / Hamilton Standard 54H60-77 propulsion, Lower Fuselage C-band radar, Tail Doppler X-band radar, SFMR, and AVAPS II GPS dropsonde systems.
  <https://www.omao.noaa.gov/aircraft-operations/aircraft/lockheed-wp-3d-orion>
- **NOAA AOML Hurricane Research Division (HRD) Aircraft Radar & Instrumentation Documentation** (public domain): LF C-band (5370 MHz) and TDR X-band (9315 MHz) scan geometry, Flight Director hurricane eyewall radial profiles, and AVAPS dropsonde telemetry.
  <https://www.aoml.noaa.gov/hrd/about_hrd/aircraft.html>
- **US Navy / Lockheed P-3C Orion Flight Deck Photographs** (NARA / US Navy DN-ST-86 series, public domain): 4×4 center Allison T56-A-14 engine instrument matrix (Torque/SHP, TIT, % RPM, Fuel Flow), dual ganged 4-lever power quadrant, landing gear/flap indicators, and PB-20N AFCS panel.
  <https://commons.wikimedia.org/wiki/Category:Lockheed_P-3_Orion_cockpits>
- **NOAA Photo Library — WP-3D Flight Deck & Hurricane Hunter Cabin** (public domain): N42RF/N43RF classic-era analog engine stack, weather radar MFD, Flight Director workstation, and aft AVAPS dropsonde launch station.
  <https://photolib.noaa.gov/Collections/Flying-with-NOAA>
- **MS33558 (ASG), Revision C**: standard US military aircraft instrument dial numerals and lettering.
  <https://everyspec.com/MS-Specs/MS3/MS33000-MS33999/MS33558C_13545/>

## Reuse by instrument ID

Look up each ID in [instruments.json](instruments.json) for its mechanism parameters, units, graduations, markings, and signal source. Follow `layout[].slot` to `profiles[].slots` in [artwork.json](artwork.json). Confidence levels distinguish **sourced** (directly verified on NOAA WP-3D / P-3C flight deck photographs and handbooks), **fitted** (calibrated scale geometry matching standard MIL-spec dials), and **assumed** (interface convention where exact sub-model serial differs).

| Instrument ID | Name and scale | Evidence for the pattern | Limits on reuse |
|---|---|---|---|
| `airspeed` | Airspeed indicator, 40–450 kt (VMO 405 kt) | [Sourced: NASA 548-HDBK-0001 & P-3C/WP-3D flight deck][nasa] | Nonlinear knot scale fitted to 40–450 kt range; PEC belongs to the aircraft installation. |
| `altimeter` | Sensitive barometric altimeter, 0–50,000 ft | [Sourced: NOAA WP-3D flight deck & AAU-19 class][noaa_photo] | 28.1–31.0 inHg Kollsman subscale; three-pointer C-12 face geometry used as analogue. |
| `vertical_speed` | Vertical speed indicator, ±6,000 fpm | [Sourced: P-3C/WP-3D flight deck & MIL-I-5079][p3_cockpit] | Symmetric ±6,000 fpm scale with zero at nine o'clock; capillary leak tau fitted. |
| `gyro_horizon` | Attitude signal for the square attitude displays | [Sourced: NOAA WP-3D Captain flight station][noaa_photo] | Supplies the gyro mechanism only; the picture is the layered `attitude-display`. |
| `directional_gyro` | Heading signal for the square situation displays | [Sourced: NOAA WP-3D Captain flight station][noaa_photo] | Supplies the gyro mechanism only; the picture is the layered `situation-display`. |
| `magnetic_compass` | Standby magnetic compass, glareshield mount | [Sourced: NOAA WP-3D center glareshield][noaa_photo] | Direct Indicate `MagneticCompass` input; deviation card not modelled. |
| `clock` | Eight-day elapsed-time aircraft clock, 2-1/4 in | [Sourced: P-3C/WP-3D Captain left sub-panel][p3_cockpit] | Direct Indicate `Clock` input displaying simulation time of day. |
| `torque_0` | Engine 1 shaft horsepower, 0–6,000 hp with an inner hundreds dial | [Sourced: P-3C panel photograph; N42RF shows the same faces][p3_cockpit] | `engine[0].torque`; the red mark stands at the 4,600 hp rating. The real scale also runs to −1,000 hp. |
| `torque_1` | Engine 2 shaft horsepower, 0–6,000 hp with an inner hundreds dial | [Sourced: P-3C panel photograph; N42RF shows the same faces][p3_cockpit] | `engine[1].torque`; the red mark stands at the 4,600 hp rating. The real scale also runs to −1,000 hp. |
| `torque_2` | Engine 3 shaft horsepower, 0–6,000 hp with an inner hundreds dial | [Sourced: P-3C panel photograph; N42RF shows the same faces][p3_cockpit] | `engine[2].torque`; the red mark stands at the 4,600 hp rating. The real scale also runs to −1,000 hp. |
| `torque_3` | Engine 4 shaft horsepower, 0–6,000 hp with an inner hundreds dial | [Sourced: P-3C panel photograph; N42RF shows the same faces][p3_cockpit] | `engine[3].torque`; the red mark stands at the 4,600 hp rating. The real scale also runs to −1,000 hp. |
| `tit_0` | Engine 1 turbine inlet temperature, 0–1,300 °C | [Sourced: P-3C panel photograph; N42RF shows the same faces][p3_cockpit] | `engine[0].itt`; red from 1,015 to 1,077 °C and at 1,200 °C, read off the photograph to about 15 °C. |
| `tit_1` | Engine 2 turbine inlet temperature, 0–1,300 °C | [Sourced: P-3C panel photograph; N42RF shows the same faces][p3_cockpit] | `engine[1].itt`; red from 1,015 to 1,077 °C and at 1,200 °C, read off the photograph to about 15 °C. |
| `tit_2` | Engine 3 turbine inlet temperature, 0–1,300 °C | [Sourced: P-3C panel photograph; N42RF shows the same faces][p3_cockpit] | `engine[2].itt`; red from 1,015 to 1,077 °C and at 1,200 °C, read off the photograph to about 15 °C. |
| `tit_3` | Engine 4 turbine inlet temperature, 0–1,300 °C | [Sourced: P-3C panel photograph; N42RF shows the same faces][p3_cockpit] | `engine[3].itt`; red from 1,015 to 1,077 °C and at 1,200 °C, read off the photograph to about 15 °C. |
| `rpm_0` | Engine 1 turbine speed, 0–120 percent with an inner units dial | [Sourced: P-3C panel photograph; N42RF shows the same faces][p3_cockpit] | `engine[0].rpm`, 100 percent at 13,820 rpm. The red mark at 100 percent is read off the photograph to about 2 percent. |
| `rpm_1` | Engine 2 turbine speed, 0–120 percent with an inner units dial | [Sourced: P-3C panel photograph; N42RF shows the same faces][p3_cockpit] | `engine[1].rpm`, 100 percent at 13,820 rpm. The red mark at 100 percent is read off the photograph to about 2 percent. |
| `rpm_2` | Engine 3 turbine speed, 0–120 percent with an inner units dial | [Sourced: P-3C panel photograph; N42RF shows the same faces][p3_cockpit] | `engine[2].rpm`, 100 percent at 13,820 rpm. The red mark at 100 percent is read off the photograph to about 2 percent. |
| `rpm_3` | Engine 4 turbine speed, 0–120 percent with an inner units dial | [Sourced: P-3C panel photograph; N42RF shows the same faces][p3_cockpit] | `engine[3].rpm`, 100 percent at 13,820 rpm. The red mark at 100 percent is read off the photograph to about 2 percent. |
| `fuel_flow_0` | Engine 1 fuel flow, 0–2,400 lb/h | [Sourced: P-3C panel photograph; N42RF shows the same faces][p3_cockpit] | `engine[0].fuel_flow`; the photograph shows no coloured limits. |
| `fuel_flow_1` | Engine 2 fuel flow, 0–2,400 lb/h | [Sourced: P-3C panel photograph; N42RF shows the same faces][p3_cockpit] | `engine[1].fuel_flow`; the photograph shows no coloured limits. |
| `fuel_flow_2` | Engine 3 fuel flow, 0–2,400 lb/h | [Sourced: P-3C panel photograph; N42RF shows the same faces][p3_cockpit] | `engine[2].fuel_flow`; the photograph shows no coloured limits. |
| `fuel_flow_3` | Engine 4 fuel flow, 0–2,400 lb/h | [Sourced: P-3C panel photograph; N42RF shows the same faces][p3_cockpit] | `engine[3].fuel_flow`; the photograph shows no coloured limits. |
| `fuel_qty_left` | Port Wing Fuel Quantity (Tanks 1 & 2), 0–2,000 gal | [Sourced: NASA 548-HDBK-0001 5-tank fuel system & pedestal deck][nasa] | Dual opposing pointers (`tank_1` outboard, `tank_2` inboard); center Tank 5 totalized separately in FDM. |
| `fuel_qty_right` | Starboard Wing Fuel Quantity (Tanks 4 & 3), 0–2,000 gal | [Sourced: NASA 548-HDBK-0001 5-tank fuel system & pedestal deck][nasa] | Dual opposing pointers (`tank_4` outboard, `tank_3` inboard); tank names are specific to this aircraft. |

### Layered instruments by profile

`artwork.json` lists under `layered` the panel places that take each of these. Their drawings and scales are in `adapters/sim-indicate/src/analog/flight_deck` and `law.rs`, and moving plates carry the live signals. Shapes were read off photographs of the N42RF and P-3C flight decks; angles measured on them are good to about 4°.

| Profile | Name and scale | Evidence for the pattern | Limits on reuse |
|---|---|---|---|
| `attitude-display` | Square electronic attitude display with slip mark | [Sourced: NOAA WP-3D flight deck photographs][noaa_photo] | Simplified picture; flight-director bars, mode legends and speed scale are not modelled. |
| `situation-display` | Square electronic compass display with course and glideslope | [Sourced: NOAA WP-3D flight deck photographs][noaa_photo] | Simplified picture tied to NAV1 or NAV2; the real display's other pages are not modelled. |
| `standby-attitude` | Standby attitude indicator, 2-1/4 in | [Sourced: NOAA WP-3D flight deck photographs][noaa_photo] | Shares the main attitude signal, so it cannot show a disagreement. |
| `radar-altimeter` | Radar altimeter, 0–5,000 ft | [Sourced: P-3 cockpit photographs][p3_cockpit] | Scale angles measured from one photograph. Ranges the simulator's own terrain and sea. |
| `angle-of-attack` | Angle of attack, 0–30 units | [Sourced for the case and place: P-3 cockpit photographs][p3_cockpit] | Assumed: one unit is one degree, caution begins at 12 and the red at 17. |
| `flap-position` | Wing flap position, percent | [Sourced for the case and place: P-3 cockpit photographs][p3_cockpit] | Detent percentages follow the flight model's 0°, 10°, 18° and 40°. |
| `air-temperature` | Outside air temperature, °C | [Sourced for the case and place: P-3 cockpit photographs][p3_cockpit] | Reads the still air, without the heating of a probe at speed. |
| `brake-pressure` | Brake hydraulic pressure, 0–4,000 psi | [Sourced for the case and place: P-3 cockpit photographs][p3_cockpit] | The hand is fixed at 3,000 psi; no hydraulic system is modelled. |
| `gear-position` | Three-wheel landing gear indicator | [Sourced for the place: NOAA WP-3D flight deck photographs][noaa_photo] | One extension signal drives all three windows. |

### Fixed artwork by key

These keys live in `artwork.json` under `fixed`. They provide static baked display faces for flight-deck and mission-cabin scientific CRT/LCD screens, fire/caution annunciator strips, and the PB-20N AFCS panel.

| Artwork ID | Name | Evidence for the pattern | Limits on reuse |
|---|---|---|---|
| `weather_radar_ppi` | NOAA LF C-Band Weather Radar PPI Hurricane Eyewall Display | [Sourced: NOAA AOML/HRD LF C-band 5370 MHz radar display][noaa_hrd] | In flight the face shows the picture `sim-radar` scans from the simulated storm. The artwork, a static representative Category 4 eyewall, stands in only where no radar runs. |
| `flight_director_profile` | Flight Director Radial Wind & Pressure Profile Display | [Sourced: NOAA AOML/HRD Flight Director workstation][noaa_hrd] | Static representative eyewall penetration tangential-wind and pressure-trough trace. |
| `doppler_tdr_console` | Tail Doppler Radar (TDR) X-Band Vertical Cross-Section | [Sourced: NOAA OMAO & HRD TDR 9315 MHz F/AST dual-beam radar][noaa_omao] | In flight the face shows the slices and the wind `sim-radar` works out from the simulated storm's echoes. The artwork, a static reflectivity cross-section, stands in only where no radar runs. |
| `avaps_dropsonde_display` | AVAPS II GPS Dropsonde 4-Channel Telemetry Screen | [Sourced: NOAA Photo Library WP-3D dropsonde console][noaa_photo] | Static 4-channel SNR and atmospheric sounding screen; SFMR readout representative only. |
| `laptop_chart` | Flight track on the cabin laptops | [Assumed content; NOAA photographs of the consoles in general][noaa_photo] | Static figure-4 pattern over a storm, following no flight. A reference photograph shows a lit laptop on the flight director's desk, but its web page was not recorded and its screen shows a table, not this chart. |
| `flight_level_log` | Log sheet on the cabin clipboards | [Assumed content; NOAA photographs of the consoles in general][noaa_photo] | Static, invented entries for one inbound leg; no source shows a filled-in sheet. |
| `overhead_engine_gauges` | Engine oil gauges on the overhead panel, five rows of four | [Sourced for round gauges, four across: P-3 cockpit photographs][p3_cockpit] | Assumed quantities, scales and coloured arcs, since none is legible. The hands do not move. |
| `master_caution_annunciator` | Warning light column right of the engine gauges | [Sourced: P-3C/WP-3D glareshield & center-right warning stack][p3_cockpit] | One unlit column of tiles as in the photographs. Assumed legends, since none is legible, and no live warnings. |
| `afcs_autopilot_panel` | PB-20N / AFCS Autopilot Control & Turn Knob Plate | [Sourced: P-3C/WP-3D aft center pedestal][p3_cockpit] | Static faceplate and turn-control index; cockpit control joint animates physical knob. |

## Choices where the sources are silent

- **Lettering:** All dial numerals and legends use the pinned `us-ms33558` stroke face ([MS33558][ms33558]), condensed slightly on primary flight instruments and regular weight on the 4×4 engine matrix.
- **Mechanism carriers:** `syspack` has no horsepower or fuel-flow mechanism, so `torque_0..3` and `fuel_flow_0..3` use `PressureGauge` with its unit read as horsepower and pounds per hour.
- **Turbine speed:** `rpm_0..3` keeps shaft speed (`0–16,584 rpm`) as its value and prints percent, so `engine[n].rpm` drives it without a scale factor.
- **Fixed scientific displays:** NOAA Hurricane Hunter mission consoles (LF C-band PPI, Flight Director profile, TDR X-band cross-section, AVAPS II dropsonde telemetry) are authored in `artwork.json` `fixed` as high-contrast vector CRT/LCD faces for baking into the cockpit/cabin `DisplayAtlas`.

[nasa]: https://airbornescience.nasa.gov/sites/default/files/P-3B%20Experimenter%20Handbook%20548-HDBK-0001.pdf
[noaa_omao]: https://www.omao.noaa.gov/aircraft-operations/aircraft/lockheed-wp-3d-orion
[noaa_hrd]: https://www.aoml.noaa.gov/hrd/about_hrd/aircraft.html
[p3_cockpit]: https://commons.wikimedia.org/wiki/Category:Lockheed_P-3_Orion_cockpits
[noaa_photo]: https://photolib.noaa.gov/Collections/Flying-with-NOAA
[ms33558]: https://everyspec.com/MS-Specs/MS3/MS33000-MS33999/MS33558C_13545/
