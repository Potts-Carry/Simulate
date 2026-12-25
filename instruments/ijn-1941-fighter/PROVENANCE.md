# ijn-1941-fighter: provenance

Instruments of the A6M carrier fighter panel, first used by the A6M2 Model 21 c/n 4593.

Two US Navy photographs of July 1942 show that aircraft's own panel ([Pacific Wrecks][salvage]); they decide which
gauge sits in which hole. Hole positions and scale angles are measured on a sharper photograph of a preserved
A6M5a (Model 52 Ko) panel, whose pattern matches the 1942 photograph within 1.5 mm RMS over 11 holes.
The dial ranges were compared with the sketches of a captured Model 21 in the US Army Air Forces summary IIS 59 (1942).
Hole positions, their residuals and the measured scale angles are in `vehicles/a6m2/design/cockpit_panel.json`.

## Reuse by instrument ID

| ID | Name | Evidence | Limits |
|---|---|---|---|
| `airspeed` | Airspeed indicator | Navy Model 3, 80 mm, 40 to 300; [preserved instrument][asi] | Scale angles from the A6M5a panel; instrument error unknown and left at zero |
| `altimeter` | Altimeter, one hand | A6M5a panel; [photograph][panel] | The large figures 0 to 4 are 72 degrees apart within about 2 degrees, so one turn is five kilometres; the small 6 to 8 belong to the second turn. The hand's size is read by eye. Lag and range are assumed; the photograph shows no pressure window, so none is drawn |
| `rate_of_climb` | Rate of climb indicator | A6M5a panel and the Model 21 sketch; [photograph][panel] | Even spacing and the lag are assumed |
| `manifold_pressure` | Manifold pressure gauge | Navy Model 2, 80 mm, -45 to +25; [preserved instrument][boost] | Even spacing assumed; the red arc follows the photograph |
| `tachometer` | Tachometer | A6M5a panel; [photograph][panel] | Even spacing assumed |
| `pressure_pair` | Double pressure gauge | A6M5a panel; [photograph][panel] | Oil on the left and fuel on the right are inferred from the ranges. The fuel hand turns anticlockwise, which the shared gauges cannot do, so that side has numbers and no hand |
| `oil_temperature` | Oil temperature gauge | A6M5a panel; [photograph][panel] | Quantity inferred from the range |
| `gyro_horizon` | Artificial horizon | Seen in c/n 4593; [photograph][salvage] | Drawn with the simulator's standard face, not the Japanese one |
| `turn_and_bank` | Turn and bank indicator | Seen in c/n 4593; [photograph][salvage] | Drawn with the simulator's standard face, not the Japanese one |
| `magnetic_compass` | Liquid compass | Seen in c/n 4593; [photograph][salvage] | Drawn with the simulator's standard face, not the Japanese one |
| `clock` | Aircraft clock | A6M5a panel; [photograph][panel] | Drawn with the simulator's standard face, not the Japanese one |

The Japanese words on the dials are not reproduced. Numbers use the MS33558 typeface as a stand-in.

Five more dials of the panel carry gauges whose quantity is not established. They stay blank and unnamed.

[asi]: https://airandspace.si.edu/collection-objects/indicator-airspeed-japanese-navy-model-3/nasm_A19601008000
[boost]: https://airandspace.si.edu/collection-objects/indicator-manifold-pressure-japanese-navy-model-2/nasm_A19650099000
[panel]: https://commons.wikimedia.org/wiki/File:Instrument_panel_of_Mitsubishi_A6M_Zero_Type_52_Kou.jpg
[salvage]: https://pacificwrecks.com/aircraft/a6m2/4593/salvage/a6m2-zero-cockpit-mid.html
