# Panel flight tests

**Before flight** use the staging build. Under Receivers → Connection details → Panel wire log,
check that raw capture is on and that storage is available. For ramp questions only, follow
the ground test steps. For a constraint, put the original reading in **Before**. Resend the route
and fill in **After** from the panel, entering `none` if it disappeared. For the send check,
wait 60 seconds before accepting. Finish each hold check while that hold is active.
No extra equipment, subscription or connection is needed.

**Check the HUD altimeter on the ground.** In the first-person HUD, tap **Set baro**
or the current setting. Choose inHg or hPa. Drag the dial or tap − or + to dial
the same setting as the panel altimeter. The app cannot read or change the panel
setting. Compare the **BARO FT** reading with the panel altitude. They should
agree within **50 ft**. If they differ by more, check both settings and record
the difference. The recorder captures the HUD setting automatically. A note
cannot supply it. **Use GPS altitude** clears the selection.

**In flight** fly normally. Do not operate the test programme, make notes or fly a manoeuvre
for a test. Missing evidence can wait for another flight. The checks never change a setting,
send a message to the panel or raise an in-flight alert.

**On the ground**, including after ramp checks or landing, open Flight report in Receivers.
Choose **Current recording** or **All saved flights**. At home, saved reports are available
without a panel or a GPS fix. A connected panel requires confirmed ground status. Airborne
status blocks reports and takeoff cancels analysis. Share exports report JSON that may include
route messages. Share flight exports a private recording. Keep originals local. For multiple
flights, use the offline tool from the repository root. Substitute flight folders or old TSV
files for the sample paths.

```sh
cargo build --release -p flightdeck-flighttest --locked
tool=target/release/flightdeck-flighttest
"$tool" list
"$tool" list --needs-reference flight1 flight2
"$tool" report flight1 flight2 --reference refs > report.json
"$tool" report flight1 flight2 --reference refs --markdown > report.md
"$tool" redact flight1 new-folder
```

Omit `--reference refs` to work without archives. The fetch list contains station codes and
UTC hours only. A failed recording is listed as excluded with its reason. A cut recording
can still contribute a verified prefix. Times are elapsed milliseconds, flights in input order.
A gap resets measurements. Each flight contributes its strongest continuous count, except
that pressure-check exposure adds every observed airborne interval across all flights.

**Contradicted** results come first, followed by early conflicts marked **Not enough data**.
**Not seen** means no observation. **Settled** qualifies a hypothesis for human review only.
[The catalogue](catalog.toml) requires 10 airborne hours for candidate pressure alerts,
30 minutes for GPS and link quality, three landings and 60 samples per cabin speed bin.
Bias and axis checks need 100 samples of each kind, slip scale needs 50. An ordinary
fly-by needs a closing track within 1.5 NM and a new leg starting at the previous fix.
OBS keeps the 0.3 NM limit.

`redact` removes positions, attitude, heading, motion and both pressure readings within
5.04 NM of every endpoint, ground fix, stop, takeoff and landing. It keeps motion and pressure
only in known airborne intervals bracketed by fresh outside fixes with no receiver reporting
inside. It drops identities, notes, private or unsupported records and untrusted fixes.
It refuses an existing destination, a cut recording, a gap at either end, uncertain ground
endpoints or exceeded safety limits. Inspect the remaining track before sharing. Analyse
the original for complete evidence. Never commit recordings or references.

## Optional ground references

Each file is a JSON array, up to 4 MiB. Each object has `from` and `until` in RFC 3339 UTC
and the fields below. Use non-overlapping windows for a given key. Coordinates are signed
decimal degrees, east positive. Supply pressure in hPa, altitude in feet.

| File | Fields |
| --- | --- |
| variation.json | `station` (OBS fix identifier), `east` (signed degrees) |
| metar.json | `station`, `issue` (DDHHMMZ), `text` after the issue group. For landings also `lat`, `lon`, `elevation_ft`, `qnh_hpa` |
| advisories.json, tfr.json | `id` as `fisb-product-YY-number` with `-LOC` for nonblank locations, optional `text`, `cancelled` (boolean), `base_ft`, `top_ft`, `points`. Use only identified TFRs in tfr.json |
| radar.json | `product` (63 or 64), `block` (number), `bins` (128 integer levels in wire order) |
| adsb.json | `own` and `address` as six uppercase hex digits, `own_ft`, target `lat`, `lon`, `relative_ft` above ownship, `alert` boolean |
| aircraft.json | `pressurized` boolean for a known pressurized aircraft |

METAR and TWGO text use only `text`. Whitespace and line breaks collapse to single spaces,
one trailing `=` is removed and all other characters must match exactly. Graphics compare
only supplied shape fields. For TFRs encode the report year digit with a leading zero.
Use `radius_nm` for a cylinder (0.1 NM tolerance) and `start_utc_s` and `end_utc_s` for
exact UTC seconds. Supply `cancelled` for withdrawals. Local notices, non-TFR FDC
text and empty renewals supply no TFR text evidence. The virtual flight includes
a local NOTAM with the same year and number, a 30 NM cylinder and a window
lasting fourteen months. These layouts are from public decoders, not yet seen on our receiver.
For `points` use a list of `[lat, lon]` pairs or objects with
`lat` and `lon`. Vertices match one to one within 0.1 NM in any order or direction, ignoring
a repeated closing point. A row with no fields for the received kind contributes no evidence.
Each advisory and TFR check requires three different report IDs. The other archive checks
need 10 weather texts, 20 radar blocks and 20 traffic matches across at least three aircraft.

Run `cargo test --release -p flightdeck-flighttest --locked -- --nocapture` for the
independent synthetic flight matrix and three-hour timing test. No network is used.
