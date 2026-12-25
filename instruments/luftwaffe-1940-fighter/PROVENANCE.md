# luftwaffe-1940-fighter: provenance

Instruments of the Bf 109 E panel, first used by the Bf 109 E-4 W.Nr 4101.

Positions, equipment numbers and scale angles are read from the plate of the Messerschmitt parts list for the Bf 109 E
(January 1941, instruments 109.911). The names come from the maintenance manual, Anlage 6. No photograph of the
instruments of W.Nr 4101 itself in 1940 was found. Readings and their residuals are in
`vehicles/bf109e4/design/cockpit_panel.json`.

## Reuse by instrument ID

| ID | Equipment number | Limits |
|---|---|---|
| `airspeed` | Fl 22231 | Scale angles good to about 8 degrees; instrument error left at zero |
| `altimeter` | Fl 22320 | Dial and range from the RLM [data sheet][fl22320] of March 1938. The hand turns once in one kilometre. The real dial shows the whole kilometres in a window at the bottom and the pressure setting in one at the top; the shared altimeter has neither for this dial, so the hand alone does not tell 1,300 m from 4,300 m. Lag assumed |
| `manifold_pressure` | Fl 20550 | Even spacing fitted to the numbers |
| `tachometer` | Fl 20222-3 | Even spacing fitted to the numbers; one number lies 18 degrees off it |
| `pressure_pair` | Fl 20512-2 | The simulator does not publish the fuel pressure yet, so that hand rests. The oil hand turns anticlockwise, which the shared gauges cannot do, so that side has numbers and no hand |
| `fuel_quantity` | Fl 20723 | The real hand turns about a point below the middle of the face |
| `oil_temperature` | Fl 20343 | As for the fuel gauge |
| `coolant_temperature` | Fl 20342-2 | As for the fuel gauge. The simulator does not publish the coolant temperature yet, so the hand rests |
| `turn_and_bank` | Fl 22402 | Drawn with the simulator's standard face |
| `magnetic_compass` | Fl 23211 | Drawn with the simulator's standard face |
| `clock` | Fl 23885 | Drawn with the simulator's standard face |

Numbers use the MS33558 typeface as a stand-in. Dial labels in a pack are plain ASCII,
so the temperature gauges say C without a degree sign. The propeller pitch indicator (Fl 18503-2) has no counterpart in the
simulator and stays blank.

[fl22320]: https://forum.il2sturmovik.com/topic/3439-hohenmesser-fl-22320/
