# ijn-1941-bomber: provenance

Flight and engine instruments of the G4M1 attack bomber, first used by `vehicles/g4m1`.

No photograph at hand resolves a dial of a G4M1. The one cockpit photograph
([Australian War Memorial P00001.370][awm], 1945, a later aircraft) shows a panel with an arched
top, dials on both sides and a wide middle bay, but no scale can be read. So:

- the dial patterns are those of the Navy's own instruments of the period, as fitted to its fighter;
- which gauge sits in which hole is ASSUMED, and so are the hole positions;
- 17 of the 28 holes stay blank, because nothing says what they held.

Scale angles were read to about 2 degrees on a flattened photograph of a preserved A6M5a panel
([Kakamigahara museum, by Motokoka, CC BY-SA 4.0][panel]). No picture is shipped.

## Reuse by instrument ID

| ID | Name | Evidence | Limits |
|---|---|---|---|
| `airspeed` | Airspeed indicator | Navy Model 3, 80 mm, 40 to 300; [preserved instrument][asi] | Scale angles from the A6M5a panel; instrument error unknown and left at zero |
| `altimeter` | Altimeter in metres | The Navy pattern has one hand, five kilometres to the turn; [photograph][panel] | Stand-in: the simulator's altimeter with three hands, 1,000 m to the turn of the long one. The reading is right, the face is not |
| `rate_of_climb` | Rate of climb indicator | A6M5a panel; [photograph][panel] | Even spacing and the lag are assumed |
| `manifold_pressure_0` | Manifold pressure gauge, left engine | Navy Model 2, 80 mm, -45 to +25; [preserved instrument][boost] | Even spacing assumed; the red arc follows the photograph |
| `manifold_pressure_1` | Manifold pressure gauge, right engine | Navy Model 2, 80 mm, -45 to +25; [preserved instrument][boost] | As the left one |
| `tachometer_0` | Tachometer, left engine | A6M5a panel; [photograph][panel] | Even spacing assumed; a two-hand gauge for both engines is as likely |
| `tachometer_1` | Tachometer, right engine | A6M5a panel; [photograph][panel] | As the left one |
| `gyro_horizon` | Artificial horizon | Assumed fitted; [photograph][awm] shows only the panel | The simulator's standard face, not the Japanese one |
| `turn_and_bank` | Turn and bank indicator | Assumed fitted; [photograph][awm] shows only the panel | The simulator's standard face, not the Japanese one |
| `magnetic_compass` | Magnetic compass | Assumed fitted; [photograph][awm] shows only the panel | The simulator's standard face, not the Japanese one |
| `clock` | Aircraft clock | Assumed fitted; [photograph][awm] shows only the panel | The simulator's standard face, not the Japanese one |

The airspeed, climb, manifold pressure and tachometer patterns match those of the A6M fighter
panel. If both packs ship, the shared dials should move to one place.

[asi]: https://airandspace.si.edu/collection-objects/indicator-airspeed-japanese-navy-model-3/nasm_A19601008000
[awm]: https://www.awm.gov.au/collection/P00001.370
[boost]: https://airandspace.si.edu/collection-objects/indicator-manifold-pressure-japanese-navy-model-2/nasm_A19650099000
[panel]: https://commons.wikimedia.org/wiki/File:Instrument_panel_of_Mitsubishi_A6M_Zero_Type_52_Kou.jpg
