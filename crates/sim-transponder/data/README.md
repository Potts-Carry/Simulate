# Airport beacon radars

The transponder answers one fixed snapshot of radars. It holds no outages, no
hours of operation and no promise of coverage. Use it for the simulated
transponder only.

`radars.bin` lists the 292 airports to which the FAA gives a surveillance
radar or a beacon radar, a few of them outside the United States. Each radar is taken to stand at its
airport's reference point. The FAA also names 28 radars of approach control
facilities without saying where they stand, and does not list those of the en
route network. Neither is in the file.

## Sources

| Local name | Source | SHA-256 |
|---|---|---|
| `28DaySubscription_Effective_2026-11-26.zip` | [FAA NASR cycle of 26 November 2026](https://www.faa.gov/air_traffic/flight_info/aeronav/Aero_Data/NASR_Subscription/2026-11-26/) | `beb1109e5fdcdddecd068eb307715ed1975347ef4ef8c4ae8144d2f0209c6484` |

## Rebuild

Use Python 3 and run these from the Simulate root. The tool takes the 28-day
subscription and prints its hash.

```sh
python3 -I crates/sim-transponder/tools/build_radars.py /path/to/28DaySubscription_Effective_2026-11-26.zip
shasum -a 256 crates/sim-transponder/data/radars.bin
cargo test --locked -p sim-transponder
```

`radars.bin` hashes to
`0249871ab67948bee0ee28e9d03cf9879a1e34817c0567166059c9865880256a`.

## Records

A record has 16 bytes, all numbers little-endian, sorted by airport: the
identifier in four ASCII bytes padded with zeros, signed 32-bit latitude and
longitude in 10⁻⁷ degrees, and a float32 elevation in metres above mean sea
level.
