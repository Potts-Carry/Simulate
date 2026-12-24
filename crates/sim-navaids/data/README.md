# Radio navigation stations

The receivers load two fixed snapshots once. They hold no NOTAMs, no
real-time station status and no promise of coverage. Use them for the
simulated receivers only.

- `radios.bin` lists 4,962 transmitters of the VHF navigation band: 3,410
  VORs of the whole world and 1,552 US localizers, LDA and SDF among them,
  1,380 with a glide slope.
- `beacons.bin` lists what the FAA alone publishes: 2,046 DMEs, 377 NDBs, 380
  marker beacons and the course widths of the 1,552 localizers. Outside the
  United States there are none of these.

The receivers hear no back courses. `I-PKN` at Aspen guides missed approaches
and departures on its back course, so there it is silent.

## Sources

| Local name | Source | SHA-256 |
|---|---|---|
| `28DaySubscription_Effective_2026-11-26.zip` | [FAA NASR cycle of 26 November 2026](https://www.faa.gov/air_traffic/flight_info/aeronav/Aero_Data/NASR_Subscription/2026-11-26/) | `beb1109e5fdcdddecd068eb307715ed1975347ef4ef8c4ae8144d2f0209c6484` |
| `NAV.zip` | [FAA NAV](https://nfdc.faa.gov/webContent/28DaySub/extra/26_Nov_2026_NAV_CSV.zip) | `83ea508100751172382104fc589f060512dfe3c72e4a976fdae8d6a39269089d` |
| `ILS.zip` | [FAA ILS](https://nfdc.faa.gov/webContent/28DaySub/extra/26_Nov_2026_ILS_CSV.zip) | `467dea3d566a4095450df1d2063cbbd50dc4ad9ff825c160779cfd1c126bd7e0` |
| `CIFP_261126.zip` | [FAA CIFP](https://aeronav.faa.gov/Upload_313-d/cifp/CIFP_261126.zip) | `9bf85e1d01882b215b0d4b0e3ed3c056034d24f453c8cbf9554aa84337ea8e64` |
| `navaids.csv` | [OurAirports revision 41d7249](https://raw.githubusercontent.com/davidmegginson/ourairports-data/41d7249ba8ce1dee3e6224ef419b4796041b9206/navaids.csv) | `d7292380662c33a95214945023ec0a5b13189599305fd18be739e167a97a9bd1` |

[OurAirports](https://ourairports.com/data/) releases its data into the
public domain. Its VORs supplement the FAA list outside US territories.

## Rebuild

Use Python 3 and run these from the Simulate root. The first tool takes a
folder with `NAV.zip`, `ILS.zip` and `navaids.csv`, the second the 28-day
subscription and the coded procedures. Both print the hashes of what they read.

```sh
python3 -I crates/sim-navaids/tools/build_radios.py /path/to/inputs
python3 -I crates/sim-navaids/tools/build_beacons.py /path/to/28DaySubscription_Effective_2026-11-26.zip /path/to/CIFP_261126.zip
shasum -a 256 crates/sim-navaids/data/*.bin
cargo test --locked -p sim-navaids
```

`radios.bin` hashes to
`0f6033e7eab88e13b30391bbb230514660b9e0bc4627485a21c3c7a39d4c1a57` and
`beacons.bin` to
`43167a8e9af002af4239b795e85c7af847c3f4ff712ffaa33d6e414d95133387`. For a new
cycle, update the sources, counts and tests together, from one cycle for both.

## Records

All numbers are little-endian. Identifiers are four ASCII bytes padded with
zeros. Positions are signed 32-bit latitude and longitude in 10⁻⁷ degrees and
a float32 elevation in metres above mean sea level.

`radios.bin` has 42 bytes a record, sorted by frequency: the identifier, the
50 kHz channel above 108 MHz, the service class, the position, float32
variation (east positive) and magnetic inbound course in degrees, then the
position and float32 angle of the glide slope, zero when there is none. Class
`I` means a localizer, `V` and `W` encode VL and VH, and `T`, `L` and `H` keep
the FAA codes. A foreign VOR gets class `L` and its reported variation, or
zero.

`beacons.bin` has 29 bytes a record, sorted by kind and frequency: the kind,
the identifier, an unsigned 32-bit frequency in hertz, the position and two
float32 figures.

| Kind | Frequency | First figure | Second figure |
|---|---|---|---|
| `D` DME | VHF channel paired with it | service volume radius, NM | none |
| `N` NDB | its own | rated range, NM | none |
| `O`, `M`, `I` marker | 75 MHz | approach course, degrees true | height of the glide path over it, metres |
| `W` localizer width | its own | half course width, degrees | none |

NDB ranges follow the power each lists, or its class where it lists none, by
the table in the FAA's own NAV record layout. Course widths follow the runway
length, with the antenna taken to stand 1,000 feet past the stop end. The
antenna of an LDA or SDF need not stand there, so its course is as wide as the
coded procedures (CIFP) list it. They list 18 of the 26; the other 8 are
assumed to be 6 degrees wide, the most common width. Where an approach lists
no glide slope, the height over its marker is assumed to be that of a path of
3 degrees to the threshold.
