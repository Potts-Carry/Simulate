# Garmin Connext Panel Protocol Notes (Live-Verified)

Findings verified against real hardware captures in `PanelConnect` and live `FlightDeckPad`
dev wire logs (`Documents/connext-dev.log`, staging builds only) on:

- **Flight Stream 210 v2.91 + GTN 650 v6.73 + GTX 345 v3.41** (`N642SP`, 2026-12-29)
- **GPS 175 v3.22** (2026-07 captures)

## 1. Record Framing & Reassembly (`flightdeck-link/src/connext/framing.rs`)

- Outer record format: `0x01`, `total_len: u16-LE`, `kind: u8`, header + body.
- Record kinds:
  - `0x02` = Control (4-byte header)
  - `0x04` = First fragment of a multi-record message (8-byte header: `src`, `svc`, `sub: u16-LE`)
  - `0x00` = Middle continuation fragment (8-byte header)
  - `0x08` = Final continuation fragment (8-byte header)
  - `0x0c` = Complete single record (`0x04 | 0x08`, 8-byte header)
- `total_len` must be validated (`req_header <= total_len <= 4_096`) to prevent stray `0x01`
  bytes inside binary traffic/weather bodies from stalling the stream decoder.
- Flight Stream 210 emits `0x04` + `0x08` continuation records every second for `svc 0x30`
  traffic (`src=0x02`) and FIS-B uplinks (`src=0x10`), with complete slots/frames straddling
  fragment boundaries.

## 2. Flight Plan Service (`svc=0x50, sub=0x1000`)

- **No altitude or VNAV constraints on the wire:** Confirmed on live GTN 650 v6.73 with
  active constraints displayed on the navigator (`KJFK` `2000 FT`, `KISP` `2500 FT`,
  `KHWV -3` `2500 FT` — all three editable fields populated). The emitted `FPN/RP` body was:
  ```text
  FPN/RP:F:N40,N40340W074588:F:SBJ,N40350W074445:F:KJFK,N40384W073467:F:KISP,N40478W073060:F:KHWV,N40489W072559:F:KHWV,N40493W072520
  ```
  Neither `FPN/RI` nor `FPN/RP` carries cruise altitude or per-waypoint VNAV constraints.
  No auxiliary `svc=0x50` or unknown service record appeared when editing those constraints.
- **Along-track offsets (`KHWV -3`, 3.0 NM before `KHWV`):**
  The GTN 650 encodes an along-track offset as a **duplicate base identifier** carrying the
  offset coordinates (`:F:KHWV,N40489W072559:F:KHWV,N40493W072520`).
  - Because `Nddmmm` precision is `±0.05 NM` (~93 m), `FlightDeckController` snaps panel
    waypoints onto database fixes/airports only within **1,000 m (~0.54 NM)** — never 10 NM —
    so ≥1 NM offsets keep their exact coordinates and are labeled `KHWV -3` / `KHWV +3`.
  - When re-sent via `FPN/RI`, labels containing whitespace (like `KHWV -3`) are encoded
    safely as bare GFP coordinates (`:F:N40489W072559`).
- **Direct-To (`..` inside `:ON:`) on `src=0x10`:**
  Live GTN 650 v6.73 Direct-To broadcasts omit `:OF:` and join the present-position
  origin and destination with `..`:
  ```text
  FPN/RP:ON:N40347W074442..SBJ,N40350W074445
  FPN/RP:ON:N40347W074442..N40404W073308
  ```
  `flightdeck-link/src/connext/plan/gfp.rs` splits `ON`/`OF` segments on `..`, labels a
  bare coordinate origin as `P.POS` (keeping coordinates), and `FlightDeckController`
  matches `activeTo` either by ident (`<= 18.52 km`) or coordinate proximity (`<= 1 km`
  for `.coordinate` waypoints) so Direct-To a user coord activates without duplicating.
- **Loaded approaches (`:AA:` / `:AP:`) on `src=0x02`:**
  Observed live when RNAV 04 was loaded at `N51`:
  ```text
  FPN/RP:F:N40,N40340W074588:F:SBJ,N40350W074445:F:N40404W073308:AA:N51:AP:R04
  ```
  `:AA:<IDENT>` arrives without coordinates (resolved against the nav DB) and `:AP:R04`
  sets `approach_tag`. While no leg is active, `src=0x10` emits bare `FPN/RP`.
- **Empty `FPN/RP` clear / delete semantics:**
  Clearing the active flight plan on GTN 650 broadcasts bare `FPN/RP` on both `src=0x02`
  and `src=0x10`. With auto-sync enabled, `FlightDeckController` clears the iPad route
  when transitioning from a previously synced panel route to bare `FPN/RP`, while
  preserving a pre-planned iPad route on initial connect to an already-empty panel.
- **Custom coordinate round-trip:**
  Outbound `FPN/RI:...:F:N40404W073308` round-tripped verbatim through GTN 650 `FPN/RP`.
- **Proactive capability negotiation:** ForeFlight sends `FPL_CAPABILITY_BODY`
  (`src=0x00, svc=0x50, sub=0x1000`, `2f 91 01 00 00 10 03`) immediately after the
  post-registration control ack, before waiting for the panel's `svc=0x50, src=0x00`.

## 3. Baro & Pressure Altitude (`svc=0x22, sub=0x0000`)

| Source | Observed Rate / Payload | Meaning |
|---|---|---|
| `src=0x00` | ~4.5–5 Hz, 4-byte `f32-LE` | **Uncorrected 29.92 inHg standard pressure altitude (PA)** in feet from encoder / GTX 345. |
| `src=0x02` | 1× on connect, `len=0` (empty) | Subscribed in `REGISTRATION_BODY`; emits empty payload on FS 210 + GTN 650 + GTX 345. |

- **Empirical verification:**
  - `1785471992-baro-29-92` (29.92 inHg): `svc=0x22, src=0x00` = `156.9–158.1 ft` (278 samples).
  - `1785472135-baro-30-12` (30.12 inHg): `svc=0x22, src=0x00` = `155.4–157.0 ft` (283 samples).
  - Live 2026-12-29 raw capture (`connext-raw-20261230-011242.tsv`, 1,701 samples over 377 s):
    `251.85–252.88 ft` (max adjacent step `0.318 ft`) with zero response to baro knob turns;
    `src=0x02` emitted only a single `len=0` empty packet at connect and nothing on knob changes.
  - Note: FS 210 advertises `0x2201` and `0x2203` in its 56-entry `CAPS` list; ForeFlight does
    not subscribe to them.
- **How to display and log baro alongside GPS on iPad/iPhone:**
  1. **Already available live:** `ownship.altitude_msl_m` (`$GPGGA` GPS MSL) and
     `ownship.pressure_altitude_ft` (`svc=0x22, src=0x00` static-port PA). Shown together in
     **Receivers → Connection details → Panel messages → Altitude**.
  2. **Baro-corrected indicated altitude:** Not sent by a standalone GTN 650 + GTX 345 +
     FS 210 stack (no Kollsman/QNH feed over Connext). To display/log indicated altitude on
     the EFB, compute `PA + (QNH_inHg - 29.92) × 1000` using local METAR altimeter or a
     pilot-entered baro setting. When a panel with an ARINC 429 air-data/baro source
     (e.g., G500/G3X/G5/GAD 29) populates `svc=0x22, src=0x02`, the dev wire logger will
     immediately capture it under `ALT-OTHER`.
  3. **Disconnected fallback:** Device `CMAltimeter` (cabin pressure) only when no panel baro
     stream is present.

## 4. Live FIS-B Weather (`svc=0x30, src=0x10, sub=0x0000`)

- Payload format: `[count: u8][count × 432 B DO-282B UAT ground uplink frames]`, fragmented
  across `kind=0x04` + `kind=0x08` (`len=433`, `865`, `1297`, `1729` for 1–4 frames).
- Verified live on 2026-12-29 from FAA ground station `40.8226°N, -74.5558°W`
  (`695` uplink blocks in 377 s, cycling all 32 UAT time slots `0..31`, `app_data_valid=1`,
  `b7=0x80`; all 424 APDU payload bytes were `0x00` on the ramp).
- `ConnextIngestor` emits `ConnextEvent::FisBUplink(Vec<u8>)` (never routed into traffic)
  and `FlightDeckSession` feeds each 432-byte frame into `FisBUplinkDecoder` → `airmass`.
- `ConnextDevWireLogger` decodes and logs airborne 11-bit DO-282B APDU Product IDs (`pids=[...]`).

## 5. Other Observed Services & Raw Unknowns

- `svc=0x10`: `src=0x00` device info (`Flight Stream 210` v2.91, `3RE007759`, `006-B1779-61`),
  `src=0x09` connected navigators (`GTN 650 6.73`, `GTX 345 3.41`), `src=0x03` 1-byte status (`0x01`).
- `svc=0x20`: `$GPGGA` (`55.8 m` MSL, geoid `33.7 m`), `$GPRMC` (`012.1°W` var), `$GPGSA`,
  plus 2-byte `src=0x10` GPS fix status (`00 00` unlocked → `02 04` 3D/DGPS locked).
- `svc=0x21`:
  - `src=0x00` (**5.00 Hz**, 16 B, `0x103F6403`): `w0..w2` mag hdg/pitch/roll (`i16-LE * 180/32768`);
    `w3..w5` (`bytes 10..15`) stayed near zero on the ramp (`mean [-6.3, -11.3, 0.0]`, ±3–6 counts;
    exact physical units/axes remain open). Note `0x3F` in `0x103F6403` matches a 6-bit mask for 6 `i16` fields.
  - `src=0x10` (**10.00 Hz**, 1 B): constant `0x01` validity/ready heartbeat.
- `svc=0x30, src=0x02`: `[0x00][N × 31 B slots]`, `32 B` (1 slot, ownship only) before GPS lock
  → `962 B` (31 slots = ownship + 30 targets) once locked. Slot 0 = ownship Mode-S & tail
  (`0xA86E47` / `N642SP`, `250 ft` PA); **`byte[26]`** tracks fix integrity (`0x00` unlocked →
  `0x0c/0x0d/0x0e/0x0f` locked).
- **Unsubscribed FS 210 `CAPS` (36 of 56 entries):**
  `0x1006–0x1008`, `0x100A`, `0x1010–0x1019`, `0x2001/2003/2005`, `0x2101`, `0x2201/2203`,
  `0x3000`, `0x5004/0x1000`, and `0x0000/0x0010/0x0011/0x0020–0x00B1` (`sub=0x2000`).

## 6. Dev Diagnostics

- Staging builds (`FlightDeckBuildGate.resolveEnvironment() == .staging`) write a redacted
  rolling log to `<Documents>/connext-dev.log` plus `parse_capture_tsv`-compatible raw
  captures to `<Documents>/connext-raw-<yyyyMMdd-HHmmss>.tsv` (auth payload bytes `8...`
  zeroed, 16 MB cap, shareable via **Share raw**), viewable in **Receivers → Connection
  details → Panel wire log (dev)**. Production builds compile the viewer out
  (`#if FLIGHTDECK_STAGING`) and keep `ConnextDevWireLogger` as a no-op.
