# usaaf-1943-fighter: provenance

Instrument and artwork sources for the P-38G-13-LO cockpit. Use the ID
index to find a pattern and the notes to assess its applicability.

## Sources

- **G-13 board, 43-2285.** A surviving P-38G-13-LO instrument panel,
  recovered at Henderson Field in 1963: the original hole pattern and board
  outline, with instruments refitted by a collector. Cited by URL only; its
  photographs are the dealer's copyright and are not part of this pack.
  <https://aeroantique.com/products/p-38g-13-lo-lightening-instrument-panel-43-2285>
- **Lockheed P-38G cockpit photographs** (USAF, public domain):
  [Left wing][wing],
  <https://commons.wikimedia.org/wiki/File:Lockheed_P-38G_cockpit_looking_in_from_right_wing_061019-F-1234P-003.jpg>.
  They agree with the G-13 board's layout: the engine group on the left,
  the flight group centre and right.
- **TM 1-413, Aircraft Instruments**, War Department, 2 February 1942:
  instrument ranges, luminous paint, fluorescent lighting, panel finish.
  <https://cdn.shopify.com/s/files/1/1343/9895/files/Aircraft_Instruments_1942.pdf>
- **Index of Army Aeronautical Equipment, Vol. 6 Instruments**, AAF Materiel
  Command, 1944: the Army types whose ranges match the G's dials.
  <https://cdn.shopify.com/s/files/1/1343/9895/files/1_Introduction_and_Index.pdf>
- **P-38H/J/L Pilot's Flight Operating Instructions** (01-75FF-1), for
  contrast and the fluorescent instrument lights on the control column.
  <http://www.airwar.ru/other/bibl/p-38pilot.pdf>

## Reuse by instrument ID

Look up each ID in [instruments.json](instruments.json) for its name, units,
mechanism and inputs. The `source` field is the simulation signal. The links
below document the historical evidence. Follow `layout.instrument` to
`layout.slot` and then `profiles[].slots` in [artwork.json](artwork.json).
An engine pair can share a face while receiving separate signals. Keep the
pointer order, graduations and typeface pins with the face.

The 43-2285 board locates the holes. Check the installed variant against
the wing photographs and [Z-4986][front] before copying the layout. A
catalogue pattern or a collector's replacement leaves the original maker
and part number open. Fit the mounts, depth, orientation and signal bindings
to the receiving aircraft. Check its calibration and limits independently.

| Instrument ID | Name and scale | Evidence for the pattern | Limits on reuse |
|---|---|---|---|
| `airspeed` | Airspeed, 50–500 mph | [D-7, Kollsman 586K-028][d7] | Nonlinear scale measured on 43-2285. Aircraft position error belongs to its installation. |
| `altimeter` | Sensitive altimeter, 0–50,000 ft | [C-12][c12] | 28.1–31.0 inHg subscale. Altitude range inferred. |
| `rate_of_climb` | Rate of climb, ±6,000 ft/min | [C-2, Bendix 1636-6A-A1][c2] | Zero at nine o’clock. The two sweeps share a 6. |
| `manifold_pressure_0` | Left manifold pressure, 10–50 inHg | [D-9][d9] | Board has finer divisions than the manual. |
| `manifold_pressure_1` | Right manifold pressure, 10–50 inHg | [D-9][d9] | Same printing, separate pressure input. |
| `tachometer_0` | Left electric tachometer, 0–3,500 rpm | [Weston 545][e4] | Hand pattern. Red line inferred. |
| `tachometer_1` | Right electric tachometer, 0–3,500 rpm | [Weston 545][e4] | Separate speed input. Check red line for the engine. |
| `suction` | Suction gauge, 0–10 inHg | [F-3 and AN5771-5][suction] | 51 divisions on 43-2285. F-4 class, exact type uncertain. |
| `hydraulic_pressure` | Hand pump pressure, 0–2,000 psi | [E-3][e3] | Label inferred. Check pipework by variant. |
| `hydraulic_system_pressure` | Hydraulic system pressure, 0–2,000 psi | [E-3][e3] | Two cases do not establish separate live inputs. |
| `engine_gage_unit_0` | Left oil 0–100 °C, oil 0–200 psi, fuel 0–25 psi | [B-7][b7] | Three hands. Fuel pressure increases counterclockwise. |
| `engine_gage_unit_1` | Right oil 0–100 °C, oil 0–200 psi, fuel 0–25 psi | [B-7][b7] | Check all three ranges and the engine index. |
| `coolant_temperature_0` | Left coolant temperature, 50–150 °C | [A-23][a23] | Scale pattern inferred from the visible fan. |
| `coolant_temperature_1` | Right coolant temperature, 50–150 °C | [A-23][a23] | Same offset pivot, separate temperature input. |
| `fuel_quantity_front` | Front reserve tanks, 0–60 US gal per side | [GE 8DJ12LAF][reserve] | Verify tank mapping and opposing pointer senses. |
| `fuel_quantity_rear` | Rear main tanks, 0–90 US gal per side | [Pilot instructions, fig. 15][tanks] | Scale estimated. Manual capacity differs. |
| `gyro_horizon` | Air-driven gyro horizon | [C-5 pattern][c5] | Attitude input. Type and depth inferred. |
| `directional_gyro` | Directional gyro with inclinometer | [TM 1-413, fig. 75][dg] | Check heading convention and separate ball input. |
| `turn_and_bank` | Turn and bank indicator | [TM 1-413, fig. 71][turn] | Hidden pivot estimated. |
| `magnetic_compass` | Direct-reading panel compass | [B-16][b16] | Bracket offset follows the installed views. |
| `synchroscope` | SLOW/FAST dial | [Kollsman 549N-06][sync] | Tentative function. Verify phase convention. |
| `clock` | Aircraft clock | [A-11 eight-day pattern][clock] | Identification tentative. |

### Fixed artwork by key

These keys live in `artwork.json` under `fixed`. A printed disc can be
mounted on a moving part. A static drawing supplies no measurement by
itself. Casework and carriers are in the aircraft's `instrument_panel`,
`cockpit_fittings` and `cockpit_controls` modules.

| Artwork ID | Name | Evidence for the pattern | Limits on reuse |
|---|---|---|---|
| `carburetor_air_temperature` | Carburetor air thermometer | [Temperature indicator catalogue][carb] | Legend inferred. Static hand. |
| `dual_indicator_right` | Aircraft pictogram indicator | [Left wing photograph][wing] | Function and legends uncertain. |
| `dual_indicator_lower` | Centre-zero indicator below altimeter | [Z-4986][front] | Static hand. Function uncertain. |
| `ammeter` | Right centre-zero indicator | [Z-4986][front] | Historical key. Current measurement unconfirmed. |
| `flap_and_gear_position` | Flap and wheel indicator mask | [A-3 pattern][a3] | Mask dimensions inferred. |
| `port_wheel_disc` | Left wheel disc | [A-3 illustration][discs] | Shares extension input. |
| `wheel_disc` | Nose and right wheel discs | [A-3 illustration][discs] | Shared extension gives no separate lock feedback. |
| `flap_disc` | Flap indication disc | [A-3 illustration][discs] | Check travel against the aircraft. |
| `dc_volts` | DC voltmeter, 0–30 V | [Main switch box, fig. 5][switchbox] | Fixed hand. Scale partly inferred. |
| `dc_amps` | DC ammeter | [Allison cockpit illustration, fig. 26B][allison] | Range estimated. Fixed hand. |
| `ignition_b5` | B-5 ignition switch dial | [Square D example][b5] | Handle shape from the specimen. Travel inferred. |
| `light_switches` | Starter and lighting plate | [Main switch box, fig. 5][switchbox] | Check serial applicability. |
| `oil_dilution` | Oil dilution switch plate | [Main switch box, fig. 5][switchbox] | Check engine pairing. |
| `rudder_trim` | Rudder trim index | [AN 01-75FF-2, fig. 76][trim] | L-series mechanism used as a proxy. |
| `primer_index` | Primer selector index | [Main switch box, fig. 5][switchbox] | Plinth located from wing views. |
| `primer_handle` | Engine primer handle legend | [Left wing photograph][wing] | Lettering and hidden skirt inferred. |
| `oxygen_pressure` | Oxygen cylinder pressure gauge | [K-1 panel][oxygen] | Type uncertain. Static hand. |
| `flow_a1` | A-1 oxygen flow indicator | [A-1 panel][oxygen] | Static float. |
| `oxygen_regulator` | Demand regulator legends | [Demand installation, fig. 27][demand] | A-12 pattern. Check the oxygen installation. |

## Choices where the sources are silent

- The [C-12](https://aeroantique.com/products/altimeter-sensitive-type-c-12)
  and a [second example][c12]
  show a curved pressure window, five intervals per tenth of an inch and
  three distinct hands. The angular pitch of the scale (10° per tenth)
  and aperture radii are estimates from the dial. The silver edge around
  the adjusting knob follows the refitted 43-2285 instrument.
- The [Weston 545][e4]
  supplies a pattern for the diamond hand, zero and lower lettering. The two
  Z-4986 highlights imply a cap radius near 5–6 mm over a dark 12 mm radius
  disc. The ears follow TM 1-413 fig. 18. Maker and depths are estimates.
- Projecting 27.5 to 31.2 mm radii onto the rectified tachometers gives
  about 7.8 degrees per 100 rpm. The common scale spans 272.5 degrees,
  centred at 1,750 rpm. The red line at 3,000 rpm is inferred.
- The [D-9 illustration][d9]
  and TM 1-413 fig. 9 supply the hand, balance and absolute pressure legend.
  The two 43-2285 faces have half-inch divisions at about 4° (one inch
  in the manual). The D-9 tip and balance centre lie at about 0.86 and
  0.40 of the face radius. Stroke weights and cap relief are estimates.
- The [1942 B-7][b7]
  supplies the hand profiles, units and pressure scale spacing. The continuous
  curves follow Z-4986 and the starboard unit on the loose board. Both
  pressure hands point down in Z-4986. The fuel scale rises
  counterclockwise. Pivots, endpoints and colour are estimates.
- The 21 graduation centres on the [A-23 scale][a23]
  give a sweep of about 120°, with closer spacing at both ends. The
  shaft lies about half a dial radius below the centre. The lower mask
  and hand lengths also use the chord and highlights in Z-4986. The
  face pattern is a proxy and implies no engine limits.
- The upper thermometer uses the [carburetor thermometer scale][carb].
  The 19 ticks span about 92°. The legend is inferred from the refitted
  gauge. The static hand follows the visible segment in Z-4986.
- The [E-3 illustration][e3]
  supplies the short hand, balance and screws. Use the right scale on
  43-2285 and the two panel labels. The left dial legend is estimated.
  [Figure 17](https://img1.wsimg.com/blobby/go/9668d068-4850-4f0a-b24c-94fad410cae7/downloads/Pilots%20Flight%20Operating%20Instructions%20P-38.pdf?ver=1737924455517#page=19)
  restricts the pump pressure connection to the D. Two visible cases
  on the G board do not establish two live pressure sources.
- The [F-3 and AN5771-5][suction]
  show the suction hand and screw pair. Use 43-2285 for the upper
  legend, scale and approximate 20 mm hand. The central legend and top numeral in Z-4986 differ.
  See [TM 1-413 §17](https://cdn.shopify.com/s/files/1/1343/9895/files/Aircraft_Instruments_1942.pdf#page=22)
  for the 300° sweep.
- [T.O. 01-75F-1, figure 15][tanks]
  connects FRONT to the two reserves and REAR to the mains. The FRONT
  legend placement in Z-4986 agrees with the [GE 8DJ12LAF][reserve].
  Its two fans and [a second example](https://aeroantique.com/products/fuel-quantity-indicator-front-reserve-tanks-p-38-lightning-ge-8dj12laf-2)
  give 11 marks per side. Use the angular pattern under FRONT on the
  loose board for REAR. Its faint low ticks, intermediate values and
  90 gal upper reading are estimates. The figure lists 93 gal per
  main, while the simulation carries 90. E is distinct from the hands'
  unpowered position. Right hands move counterclockwise as quantity rises.
- Case centres share a projective rectification of the 2068 × 1394 board
  photograph. The large four-hole patterns set the scale using the
  [standard 2.475 in screw pitch](https://www.dynoncertified.com/downloads/documentation/general/EFIS-D10A_Installation_Maintenance_Manual_Rev_D.pdf#page=20).
  Applying this mounting standard to the G is an assumption.
  The smaller hole spacing is fitted separately. The gyro, compass and
  clock positions rely on visible rims where the hardware hides the mounts.
- Explicit face diameters take precedence over the default 0.86 case ratio.
  The daylight paint is warm ivory. The night mask retains luminous marks.
- Lettering: the 1940-43 Kollsman/Pioneer condensed style with the flagged
  one on the airspeed indicator, altimeter and rate of climb; the regular
  MS33558 forms elsewhere. Which G instruments Kollsman made is not
  established. The airspeed indicator prints full numerals, 60 to 500.
- The D-7 scale follows the single sweep on 43-2285. Use its tick
  positions for the scale law and its 29.4 mm hand for the relief.
  The [Kollsman 586K-028][d7]
  supplies the balance, zero index and front screws. Its angular spacing
  differs. The ungraduated interval below 50 mph connects to the zero
  index by interpolation. Readings below 50 mph are estimates.
- The [Bendix 1636-6A-A1][c2]
  and the [AN5825-1 plate](https://cdn.shopify.com/s/files/1/1343/9895/products/Spec_sheet_c-2_2f88a8e9-0bc8-42c0-8eab-4f656fab9430_1024x1024.jpg?v=1520313487)
  show the C-2 hand, arrows and common 6. The two scale ends span that
  number. The two sweeps use symmetric angles estimated from 43-2285.
- The two heading cases are distinguished by the inclinometer below the
  card. See [TM 1-413, fig. 75 and §132][dg]
  and the [B-16 face][b16].
  The [Army-Navy catalogue, AN5733-1](https://manuals.plus/m/94e398807b1afd384561a1221ffc5c6742ef976fe3df5e5c552c6d13718e469d.pdf#page=11)
  gives the approximate B-16 envelope and aperture. The upper layout
  offset is the bracket seat. The mounted compass projects towards the
  pilot. Its lower screws are located by the left wing view and Z-4986.
  The detached panel cannot establish this stand-off. The support shape
  and tilt are inferred. The legend follows the type, without a serial.
  Both cards increase to the left. The lower instrument also carries a
  ball driven by the same lateral specific force as the turn and bank.
  Apertures and markings follow the visible patterns. Card radii, depth
  and glass curvature are estimates.
- The gyro horizon, directional gyro, turn and bank indicator, magnetic
  compass, synchroscope and clock use Indicate flight-state inputs
  (pack kind `Direct`) without modelled gyro or compass error. The SLOW/FAST
  dial is read as a synchroscope and the small top-right dial as a clock.
  Both readings are tentative. The winding knob follows 43-2285
  (1516,608 in the 2068 × 1394 photograph). The quarter strokes, dots,
  minute divisions and hand lengths follow an [eight-day A-11][clock].
  The opposed tips and curved arrows use a [Kollsman 549N-06][sync]
  as a visual analogue. The LH legend follows the simulated left-minus-right
  phase convention. The exact units, lettering, colours and relief are estimates.
- In `artwork.json`, each profile maps slots to their scale rings in pointer
  order. Numerals use radius and height. Each graduation run gives inner
  and outer ring fractions, then stroke width in face radii. The heading
  windows use the corresponding case geometry. Invalid profiles fail to load.
- Fixed drawings describe the faceplates and replaceable discs. Traces use radii from the face centre, right and down,
  with arcs clockwise from twelve.
  The small cases below the altimeter and the pictorial dial
  have matching centre-zero scales and shafts in [Lockheed Z-4986][front].
  The plane outline in the larger case matches the left wing exposure.
  The 50–0–50 marks resemble the [Weston indicator in TM 1-413, Fig. 20](https://cdn.shopify.com/s/files/1/1343/9895/files/Aircraft_Instruments_1942.pdf#page=44),
  but the legends and tick spacing are uncertain. The holes follow
  43-2285. Its crossed temperature scale and small replacement meters differ from the installed faces.
  The slot names alone do not establish function or calibration. The
  two shafts are fixed and no luminous coating is assumed.
- The landing gear and flap mask follows the plan view in
  [Fig. 4, item 24](https://img1.wsimg.com/blobby/go/9668d068-4850-4f0a-b24c-94fad410cae7/downloads/Pilots%20Flight%20Operating%20Instructions%20P-38.pdf?ver=1737924455517#page=9)
  and the [1942 A-3][a3].
  The sector outlines and angular travel are estimates. L and R are
  visible on 43-2285 and in the [dial indication diagrams and working example][discs].
  The three wheel discs share one extension signal. The flap disc
  reads actual deflection over the model's 40 degrees of travel.
  OFF marks a missing position input. There is no independent signal
  for lock status or loss of electrical power.
- The port pressure gauge and separate flow indicator follow
  [T.O. 01-75F-1, Fig. 27][demand]
  and the right wing photograph. The three inscriptions below the
  spindle and the isolated number at twelve agree with the early
  [K-1 and A-1 panel][oxygen].
  The [five-hundred-pound scale with intervening hundreds](https://ddaymilitaria.fr/produit/manometre-oxygene-usaaf-1943-us-wwii/)
  has a different pattern. The exact gauge model is uncertain.
  There is no simulated pressure or flow input.
- The horizon bar, bank index and fixed miniature follow
  [TM 1-413, Fig. 80](https://cdn.shopify.com/s/files/1/1343/9895/files/Aircraft_Instruments_1942.pdf#page=143) and the
  [C-5 flight indicator][c5].
  The lower right knob and mounting ears follow 43-2285. The exact
  indicator type, case depth and state behind the hood are uncertain.
- The turn indicator follows [TM 1-413, Fig. 71][turn].
  The flat-ended blade, indexes and curved opening are proportioned
  from 43-2285 and Z-4986. The pivot is hidden. The blade retains the
  full tip travel of the library instrument.

[d7]: https://aeroantique.com/products/airspeed-indicator-500mph-army-type-d-7-us-army-air-corps-wwii-1
[c12]: https://aeroantique.com/products/altimeter-sensitive-type-c-12-50-000-ft-air-corps-us-army-wwii
[c2]: https://aeroantique.com/products/rate-of-climb-vertical-speed-indicator-6000-ft-min-type-c-2-us-army-air-corps
[d9]: https://cdn.shopify.com/s/files/1/1343/9895/files/3_Pressure_Manifold_Suction_Gages.pdf#page=23
[e4]: https://aeroantique.com/products/tachometer-type-e-4-weston-545-a-20-havoc
[suction]: https://cdn.shopify.com/s/files/1/1343/9895/files/3_Pressure_Manifold_Suction_Gages.pdf#page=33
[e3]: https://cdn.shopify.com/s/files/1/1343/9895/files/3_Pressure_Manifold_Suction_Gages.pdf#page=13
[b7]: https://aeroantique.com/ja/products/engine-gage-unit-for-us-army-air-force-fighters-1942
[a23]: https://cdn.shopify.com/s/files/1/1343/9895/files/6_Temperature_Indicators.pdf#page=9
[reserve]: https://aeroantique.com/products/fuel-quantity-indicator-reserve-tanks-p-38-lightning-ge-8dj12laf
[tanks]: https://img1.wsimg.com/blobby/go/9668d068-4850-4f0a-b24c-94fad410cae7/downloads/Pilots%20Flight%20Operating%20Instructions%20P-38.pdf?ver=1737924455517#page=17
[c5]: https://aeroantique.com/collections/artifacts-that-have-moved-on/products/gyro-horizon
[dg]: https://cdn.shopify.com/s/files/1/1343/9895/files/Aircraft_Instruments_1942.pdf#page=134
[turn]: https://cdn.shopify.com/s/files/1/1343/9895/files/Aircraft_Instruments_1942.pdf#page=127
[b16]: https://aeroantique.com/products/compass-direct-reading-magnetic-type-b-16-1818-4-a
[sync]: https://aeroantique.com/products/synchroscope-kollsman-549n-06-pby-catalina
[clock]: https://aeroantique.com/products/aircraft-clock-8-day-type-a-11-an-5743-tia-for-parts-or-repair
[carb]: https://cdn.shopify.com/s/files/1/1343/9895/files/6_Temperature_Indicators.pdf#page=25
[wing]: https://commons.wikimedia.org/wiki/File:Lockheed_P-38G_cockpit_looking_in_from_left_wing_061019-F-1234P-004.jpg
[front]: https://www.airplanesandrockets.com/airplanes/images2/p-38-best-of-twins-apr-1971-aam-3.jpg
[a3]: https://aeroantique.com/ja/collections/artifacts-that-have-moved-on/products/wheel-and-flap-position-indicator-type-a-3-1942-air-corps-us-army
[discs]: https://bikerglen.com/blog/ww2-landing-gear-flaps-indicator/
[oxygen]: https://hangarthirteen.org/odds-ends-14/
[demand]: https://img1.wsimg.com/blobby/go/9668d068-4850-4f0a-b24c-94fad410cae7/downloads/Pilots%20Flight%20Operating%20Instructions%20P-38.pdf?ver=1737924455517#page=70
[switchbox]: https://img1.wsimg.com/blobby/go/9668d068-4850-4f0a-b24c-94fad410cae7/downloads/Pilots%20Flight%20Operating%20Instructions%20P-38.pdf?ver=1737924455517#page=10
[allison]: https://stephentaylorhistorian.com/wp-content/uploads/2020/04/allison-v-1710-f-1943.pdf#page=34
[b5]: https://www.ima-usa.com/products/original-u-s-wwii-lockheed-p-38-lightning-a-c-type-b-5-engine-ignition-switch-by-square-d-company
[trim]: https://curioandrelic.com/fieldmanuals/misc-us-aircraft/army-model-p-38l-1-airplane-an-01-75ff-2-part-1.pdf#page=67
