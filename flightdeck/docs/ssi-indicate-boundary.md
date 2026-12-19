# SSI → `Indicate` Boundary (`flightdeck-core::ssi`)

`flightdeck-core/src/ssi.rs` and `flightdeck-core/src/ssi/{state,intent,frame}.rs` implement the pure-Rust state machine, operator intent reducer, and ENU scene frame builder for the Floating 3D Spatial Situation Instrument (`SSI`) and seamless `VR Planning` transition.

## Purity Boundary

- Zero MapLibre, Metal, RealityKit, ARKit, or Apple SDK dependencies.
- All geographic projections use `world_core::LocalTangentPlane` / WGS-84.
- All enums and structs derive `serde::{Serialize, Deserialize}` for stable cross-language C-ABI JSON transport.
- Follows `FSgame/AGENTS.md` strict invariants (`missing_docs = "deny"`, no `unsafe`, no `unwrap`/`expect`/`panic`/indexing, <= 500 lines/file, <= 80 lines/fn).

## Core Invariants

1. **Physical Bubble Lock**: In `FloatingGlobe` mode (`transition_t == 0.0`), `physical_radius_m` is locked at `0.175 m` (`35 cm` diameter) across the full zoom range (`zoom_scale_m_per_m` in `1_500.0..=45_000_000.0`). Zero projection jump when zooming or toggling `Sphere <-> Cylinder`.
2. **Smooth Mode Transition**: `step(dt_s)` clamps `dt_s` to `[0.0, 0.25]` and animates `transition_t` over `0.45 s` between `FloatingGlobe` (`0.0`) and `VrPlanning` (`1.0`).
   - `opaque_environment = (mode == VrPlanning) || (transition_t >= 0.5)`.
   - `clip_volume` expands smoothly from `0.175 m` to `Unbounded` at `transition_t >= 0.99`.
3. **Scale Ratio Direction**:
   - `zoom_scale_m_per_m`: real-world Earth metres per physical SSI metre (`1_500.0` = close runway/d-TPP view, `45_000_000.0` = whole-Earth globe with breathing room since `R_earth / 0.175 ≈ 36_405_765`).
   - `meters_per_world_meter`: `1.0 / zoom_scale_m_per_m` (physical SSI metres per real-world metre).
4. **Traffic Precedence & XR Suppression**: `traffic_markers` reuse `FlightDeckSession::snapshot_frame_traffic`, honoring `suppress_internet_adsb_in_conformal_xr`, omitting ownship shadows, and sorting by `threat DESC`, `panel_sourced DESC`, `slant_range ASC`, `track_id ASC`.
5. **d-TPP Geo-Referencing**: `SetPinnedPlateQuad` validates finite WGS-84 bounds (`lat in [-90, 90]`, `lon in [-180, 180]`) and projects all 4 corners into SSI-centered ENU metres (`plate_quad_enu_m`).

## C-ABI Surface (`flightdeck_ffi.h`)

```c
bool flightdeck_session_ssi_apply_intent_json(
    FlightDeckSession *session,
    const char *intent_json_utf8
);
void flightdeck_session_ssi_step(
    FlightDeckSession *session,
    float dt_s
);
FlightDeckByteBuffer flightdeck_session_ssi_frame_json(
    FlightDeckSession *session,
    uint64_t now_ms
);
```

## Intent JSON Schema (`SsiIntent`, `#[serde(tag = "type", rename_all = "snake_case")]`)

- `{"type":"set_mode","mode":"hidden"|"floating_globe"|"vr_planning"}`
- `{"type":"toggle_vr_planning"}`
- `{"type":"set_orientation_mode","mode":"north_up"|"heading_up"}`
- `{"type":"toggle_orientation_mode"}`
- `{"type":"pinch_zoom","factor":2.0}`
- `{"type":"orbit_drag","delta_yaw_deg":15.0,"delta_tilt_deg":-5.0}`
- `{"type":"two_hand_rotate","delta_yaw_deg":18.0}` (`12.0°` anti-misrotation deadzone)
- `{"type":"end_rotate_gesture"}` (snaps back to `0°` if deadzone was not broken)
- `{"type":"set_interaction_focus","focused":true,"gesture_active":false}` (`3.0 s` auto-return when unfocused & idle)
- `{"type":"pan_geo","delta_east_m":1500.0,"delta_north_m":-500.0}`
- `{"type":"recenter_ownship"}`
- `{"type":"set_clip_shape","shape":"sphere"|"cylinder"}`
- `{"type":"select_track","track_id":42}` (or `null`)
- `{"type":"select_waypoint","index":1}` (or `null`)
- `{"type":"set_pinned_plate_quad","corners":[[lat,lon],[lat,lon],[lat,lon],[lat,lon]]}` (or `null`)

## Upstream Migration Checklist (`~/Indicate`)

1. Move `ssi/{state,intent,frame}.rs` into `indicate-instrument-ssi` (or `indicate-instrument-volumes`).
2. Replace `FlightDeckLink` / `FlightDeckMap` input structs (`OwnshipState`, `RouteWaypoint`, `TrafficDisplayTarget`, `AirspaceRenderVolume`) with `indicate-instrument-state` equivalents inside `SsiFrameInput`.
3. Keep `SsiMode`, `SsiClipShape`, `SsiClipVolume`, `SsiIntent`, and `SsiRenderFrame` JSON schemas wire-compatible so `FlightDeckKit` / `XrSsiMetalRenderer` require zero changes.
4. Port `flightdeck-core/tests/ssi_tests.rs` as contract tests in `~/Indicate`.
