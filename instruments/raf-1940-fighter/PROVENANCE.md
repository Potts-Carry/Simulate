# raf-1940-fighter: provenance

Instruments of an RAF single-engined fighter of 1940, first used by the Spitfire Mk IIa P7666.

Which instrument sits where comes from A.P. 1565B, the Pilot's Notes of the Spitfire IIA and IIB. Positions are read from
a photograph of a recovered Mk I panel, scale angles from a Mk I cockpit of 19 Squadron photographed in September 1940
(IWM CH 1373) and, where that is not readable, from a Mk IX panel in Prague. Readings, sources and
residuals are in `vehicles/spitfire2a/design/cockpit_panel.json`. No photograph of the panel of P7666 itself was found.

## Reuse by instrument ID

| ID | Scale from | Limits |
|---|---|---|
| `airspeed` | Mk IX | Two turns, 60 to 480 mph; the 1940 photograph hides this dial |
| `altimeter` | standard three-hand type | Subscale range and lag assumed |
| `rate_of_climb` | 1940 | Upper half read, lower half mirrored; spacing between the numbers fitted |
| `tachometer` | 1940 | 1,800 to 4,000 rpm; the hand rests at the stop below that |
| `boost` | Mk IX spacing | Range of -8 to +16 lb/sq in assumed; the 1940 dial is not readable |
| `oil_temperature` | 1940 | Angles read, the values 0 to 100 C assumed |
| `radiator_temperature` | Mk IX | The simulator does not publish the coolant temperature yet, so the hand rests |
| `fuel_contents` | layout only | Lower tank, imperial gallons. The real hand hangs from above the middle and turns the other way. The real gauge reads only while a button is pressed |
| `gyro_horizon`, `directional_gyro`, `turn_and_bank`, `magnetic_compass`, `clock` | none | Drawn with the simulator's standard faces. The real turning indicator has two hands |

`artwork.json` holds printed faces without a mechanism: elevator trim, brake pressure and oxygen. The two edgewise gauges
for fuel and oil pressure have no counterpart in the simulator and are modelled as blank cases in the aircraft.

Numbers use the MS33558 typeface as a stand-in.
