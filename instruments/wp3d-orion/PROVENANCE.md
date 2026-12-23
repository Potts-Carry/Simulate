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
| `gyro_horizon` | Attitude Director Indicator (ADI), 4.25 in | [Sourced: NOAA WP-3D Captain flight station][noaa_photo] | Direct Indicate `GyroHorizon` input; no separate flight-director command bars modelled. |
| `directional_gyro` | Horizontal Situation Indicator (HSI), 4.25 in | [Sourced: NOAA WP-3D Captain flight station][noaa_photo] | Direct Indicate `DirectionalGyro` input with drum heading card and inclinometer. |
| `turn_and_bank` | Turn and slip indicator, 3-1/8 in | [Sourced: P-3C/WP-3D analog flight panel][p3_cockpit] | Direct Indicate `TurnAndBank` input; needle and ball follow standard rate convention. |
| `magnetic_compass` | Standby magnetic compass, glareshield mount | [Sourced: NOAA WP-3D center glareshield][noaa_photo] | Direct Indicate `MagneticCompass` input; deviation card not modelled. |
| `clock` | Eight-day elapsed-time aircraft clock, 2-1/4 in | [Sourced: P-3C/WP-3D Captain left sub-panel][p3_cockpit] | Direct Indicate `Clock` input displaying simulation time of day. |
| `torque_0` | Engine #1 Torque / SHP indicator, 0–5,000 SHP | [Sourced: NASA 548-HDBK-0001 T56-A-14 4,600 SHP & N42RF 4×4 stack][nasa] | PressureGauge carrier scaled 0–5,000 SHP; green 500–4,200, yellow 4,200–4,600, redline 4,600. |
| `torque_1` | Engine #2 Torque / SHP indicator, 0–5,000 SHP | [Sourced: NASA 548-HDBK-0001 T56-A-14 4,600 SHP & N42RF 4×4 stack][nasa] | Identical dial face bound to `engine[1].torque` (port inboard engine). |
| `torque_2` | Engine #3 Torque / SHP indicator, 0–5,000 SHP | [Sourced: NASA 548-HDBK-0001 T56-A-14 4,600 SHP & N42RF 4×4 stack][nasa] | Identical dial face bound to `engine[2].torque` (starboard inboard engine). |
| `torque_3` | Engine #4 Torque / SHP indicator, 0–5,000 SHP | [Sourced: NASA 548-HDBK-0001 T56-A-14 4,600 SHP & N42RF 4×4 stack][nasa] | Identical dial face bound to `engine[3].torque` (starboard outboard engine). |
| `tit_0` | Engine #1 Turbine Inlet Temp (TIT), 200–1,100 °C | [Sourced: Allison T56-A-14 limits & N42RF 4×4 engine stack][p3_cockpit] | Caution arc 977–1,077 °C, redline 1,077 °C; reads `engine[0].itt` (JSBSim `itt-c`). |
| `tit_1` | Engine #2 Turbine Inlet Temp (TIT), 200–1,100 °C | [Sourced: Allison T56-A-14 limits & N42RF 4×4 engine stack][p3_cockpit] | Identical dial face bound to `engine[1].itt` (port inboard engine). |
| `tit_2` | Engine #3 Turbine Inlet Temp (TIT), 200–1,100 °C | [Sourced: Allison T56-A-14 limits & N42RF 4×4 engine stack][p3_cockpit] | Identical dial face bound to `engine[2].itt` (starboard inboard engine). |
| `tit_3` | Engine #4 Turbine Inlet Temp (TIT), 200–1,100 °C | [Sourced: Allison T56-A-14 limits & N42RF 4×4 engine stack][p3_cockpit] | Identical dial face bound to `engine[3].itt` (starboard outboard engine). |
| `rpm_0` | Engine #1 Turbine RPM %, 0–110% (100% = 13,820 RPM) | [Sourced: NASA 548-HDBK-0001 Sec 2.2.11 & N42RF 4×4 stack][nasa] | Scale mapped in physical turbine RPM (0–15,202) with % numerals; green band 98–102%. |
| `rpm_1` | Engine #2 Turbine RPM %, 0–110% (100% = 13,820 RPM) | [Sourced: NASA 548-HDBK-0001 Sec 2.2.11 & N42RF 4×4 stack][nasa] | Identical dial face bound to `engine[1].rpm` (port inboard engine). |
| `rpm_2` | Engine #3 Turbine RPM %, 0–110% (100% = 13,820 RPM) | [Sourced: NASA 548-HDBK-0001 Sec 2.2.11 & N42RF 4×4 stack][nasa] | Identical dial face bound to `engine[2].rpm` (starboard inboard engine). |
| `rpm_3` | Engine #4 Turbine RPM %, 0–110% (100% = 13,820 RPM) | [Sourced: NASA 548-HDBK-0001 Sec 2.2.11 & N42RF 4×4 stack][nasa] | Identical dial face bound to `engine[3].rpm` (starboard outboard engine). |
| `fuel_flow_0` | Engine #1 Fuel Flow, 0–3,000 PPH | [Sourced: P-3C/WP-3D 4×4 engine matrix & NOAA burn specs][noaa_omao] | PressureGauge carrier scaled 0–3,000 PPH (`engine[0].fuel_flow`); redline 2,800 PPH. |
| `fuel_flow_1` | Engine #2 Fuel Flow, 0–3,000 PPH | [Sourced: P-3C/WP-3D 4×4 engine matrix & NOAA burn specs][noaa_omao] | Identical dial face bound to `engine[1].fuel_flow` (port inboard engine). |
| `fuel_flow_2` | Engine #3 Fuel Flow, 0–3,000 PPH | [Sourced: P-3C/WP-3D 4×4 engine matrix & NOAA burn specs][noaa_omao] | Identical dial face bound to `engine[2].fuel_flow` (starboard inboard engine). |
| `fuel_flow_3` | Engine #4 Fuel Flow, 0–3,000 PPH | [Sourced: P-3C/WP-3D 4×4 engine matrix & NOAA burn specs][noaa_omao] | Identical dial face bound to `engine[3].fuel_flow` (starboard outboard engine). |
| `fuel_qty_left` | Port Wing Fuel Quantity (Tanks 1 & 2), 0–2,000 gal | [Sourced: NASA 548-HDBK-0001 5-tank fuel system & pedestal deck][nasa] | Dual opposing pointers (`front_left`, `rear_left`); center Tank 5 totalized separately in FDM. |
| `fuel_qty_right` | Starboard Wing Fuel Quantity (Tanks 4 & 3), 0–2,000 gal | [Sourced: NASA 548-HDBK-0001 5-tank fuel system & pedestal deck][nasa] | Dual opposing pointers (`front_right`, `rear_right`); verify tank ordering per aircraft. |

### Fixed artwork by key

These keys live in `artwork.json` under `fixed`. They provide static baked display faces for flight-deck and mission-cabin scientific CRT/LCD screens, gear/flap position tiles, fire/caution annunciator strips, and the PB-20N AFCS panel.

| Artwork ID | Name | Evidence for the pattern | Limits on reuse |
|---|---|---|---|
| `weather_radar_ppi` | NOAA LF C-Band Weather Radar PPI Hurricane Eyewall Display | [Sourced: NOAA AOML/HRD LF C-band 5370 MHz radar display][noaa_hrd] | In flight the face shows the picture `sim-radar` scans from the simulated storm. The artwork, a static representative Category 4 eyewall, stands in only where no radar runs. |
| `flight_director_profile` | Flight Director Radial Wind & Pressure Profile Display | [Sourced: NOAA AOML/HRD Flight Director workstation][noaa_hrd] | Static representative eyewall penetration tangential-wind and pressure-trough trace. |
| `doppler_tdr_console` | Tail Doppler Radar (TDR) X-Band Vertical Cross-Section | [Sourced: NOAA OMAO & HRD TDR 9315 MHz F/AST dual-beam radar][noaa_omao] | In flight the face shows the slices and the wind `sim-radar` works out from the simulated storm's echoes. The artwork, a static reflectivity cross-section, stands in only where no radar runs. |
| `avaps_dropsonde_display` | AVAPS II GPS Dropsonde 4-Channel Telemetry Screen | [Sourced: NOAA Photo Library WP-3D dropsonde console][noaa_photo] | Static 4-channel SNR and atmospheric sounding screen; SFMR readout representative only. |
| `laptop_chart` | Flight track on the cabin laptops | [Assumed content; NOAA photographs of the consoles in general][noaa_photo] | Static figure-4 pattern over a storm, following no flight. A reference photograph shows a lit laptop on the flight director's desk, but its web page was not recorded and its screen shows a table, not this chart. |
| `flight_level_log` | Log sheet on the cabin clipboards | [Assumed content; NOAA photographs of the consoles in general][noaa_photo] | Static, invented entries for one inbound leg; no source shows a filled-in sheet. |
| `gear_and_flap_indicator` | WP-3D Landing Gear 3-Green & Fowler Flap Position Plate | [Sourced: P-3C/WP-3D center-right systems panel][p3_cockpit] | Static down-and-locked 3-green graphic and 4-detent flap scale (`UP`, `MAN`, `T/O`, `LAND`). |
| `master_caution_annunciator` | Master Caution & 4-Engine Fire Annunciator Matrix | [Sourced: P-3C/WP-3D glareshield & center-right warning stack][p3_cockpit] | Static annunciator tile layout; live warning illumination is handled separately by cockpit lamps. |
| `afcs_autopilot_panel` | PB-20N / AFCS Autopilot Control & Turn Knob Plate | [Sourced: P-3C/WP-3D aft center pedestal][p3_cockpit] | Static faceplate and turn-control index; cockpit control joint animates physical knob. |

## Choices where the sources are silent

- **Lettering:** All dial numerals and legends use the pinned `us-ms33558` stroke face ([MS33558][ms33558]), condensed slightly on primary flight instruments and regular weight on the 4×4 engine matrix.
- **T56-A-14 Torque & Fuel Flow mechanism carriers:** `syspack` provides `PressureGauge`, `Tachometer`, `Thermometer`, and `FuelQuantity` mechanisms; `torque_0..3` and `fuel_flow_0..3` use `PressureGauge` with `PoundsPerSquareInch` numerical scales mapped 1:1 to `0–5,000 SHP` and `0–3,000 PPH` respectively so every pointer carries physically damped second-order needle dynamics.
- **T56-A-14 RPM scaling:** `rpm_0..3` maps physical engine shaft speed (`0–15,202 RPM`, where `13,820 RPM = 100%`) directly to printed `0–110%` dial numerals so `engine[n].rpm` drives the needle accurately without an external scale factor.
- **Fixed scientific displays:** NOAA Hurricane Hunter mission consoles (LF C-band PPI, Flight Director profile, TDR X-band cross-section, AVAPS II dropsonde telemetry) are authored in `artwork.json` `fixed` as high-contrast vector CRT/LCD faces for baking into the cockpit/cabin `DisplayAtlas`.

[nasa]: https://airbornescience.nasa.gov/sites/default/files/P-3B%20Experimenter%20Handbook%20548-HDBK-0001.pdf
[noaa_omao]: https://www.omao.noaa.gov/aircraft-operations/aircraft/lockheed-wp-3d-orion
[noaa_hrd]: https://www.aoml.noaa.gov/hrd/about_hrd/aircraft.html
[p3_cockpit]: https://commons.wikimedia.org/wiki/Category:Lockheed_P-3_Orion_cockpits
[noaa_photo]: https://photolib.noaa.gov/Collections/Flying-with-NOAA
[ms33558]: https://everyspec.com/MS-Specs/MS3/MS33000-MS33999/MS33558C_13545/
