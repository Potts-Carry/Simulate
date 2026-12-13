# VHF navigation snapshot

The simulator loads `radios.bin` once. Its 4,936 entries include 3,410 VORs
and 1,526 US localizers. Of those localizers, 1,374 include a glide slope.
Use the data for the simulated receivers only. It is a fixed snapshot with
no NOTAMs, real-time station status or guaranteed coverage.

## Rebuild

Use Python 3 and the inputs below. The [FAA NASR cycle](https://www.faa.gov/air_traffic/flight_info/aeronav/Aero_Data/NASR_Subscription/2026-11-26/)
is effective 26 November 2026. [OurAirports](https://ourairports.com/data/)
releases its data into the public domain. Its international VOR list
supplements the FAA list outside US territories.

| Local name | Source | SHA-256 |
|---|---|---|
| `NAV.zip` | [FAA NAV](https://nfdc.faa.gov/webContent/28DaySub/extra/26_Nov_2026_NAV_CSV.zip) | `83ea508100751172382104fc589f060512dfe3c72e4a976fdae8d6a39269089d` |
| `ILS.zip` | [FAA ILS](https://nfdc.faa.gov/webContent/28DaySub/extra/26_Nov_2026_ILS_CSV.zip) | `467dea3d566a4095450df1d2063cbbd50dc4ad9ff825c160779cfd1c126bd7e0` |
| `navaids.csv` | [OurAirports revision 41d7249](https://raw.githubusercontent.com/davidmegginson/ourairports-data/41d7249ba8ce1dee3e6224ef419b4796041b9206/navaids.csv) | `d7292380662c33a95214945023ec0a5b13189599305fd18be739e167a97a9bd1` |

Run these commands from the Simulate root. Supply the directory containing
the three original files. The build script reports the input hashes and
replaces only the derived binary.

```sh
python3 crates/sim-scenery/tools/build_radios.py /path/to/inputs
shasum -a 256 crates/sim-scenery/data/radios.bin
cargo test --locked -p sim-scenery --lib radio
```

The snapshot hash is `8ea730c01e283fd8b90a9bf769ffd90eee683e05458c3c224f704ee48c7d5c74`.
For a new cycle, update the input references, counts and field tests together.

## Record format and limits

Each little-endian record has 42 bytes. Records sort by frequency. The
four-byte identifier uses zero padding. The next two bytes give the 50 kHz
channel above 108 MHz and the service class. `I` means localizer, `V` and
`W` encode VL and VH, and `T`, `L` and `H` retain the FAA codes. Each antenna
uses signed 32-bit latitude and longitude in 10⁻⁷ degrees and a float32
elevation in metres MSL. The first antenna precedes two float32 angles in
degrees, east-positive station variation and magnetic inbound course. The
second antenna and its float32 glide angle are zero when absent.

The [receiver model](../src/radio.rs) estimates the VOR cone of confusion,
low-altitude radio horizon and nominal service volumes. It uses the
localizer front course and measures the glide angle from the separate
paired antenna. See [FAA AIM chapter 1](https://www.faa.gov/air_traffic/publications/atpubs/aim_html/chap1_section_1.html).
An international station gets low-altitude service and falls back to
the reported magnetic variation, then zero if no variation is available.
Terrain masking, multipath, restricted sectors, back courses, DME,
Morse audio and foreign localizers remain outside the model.
