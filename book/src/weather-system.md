# Atmospheric & Weather System

The flight model, weather briefing and renderer all sample the same `WeatherWorld`.
Weather runs offline by default. Use presets for repeatable conditions, or opt in to
current station observations in the Flight Hub.

## Choosing a weather source

Press **Esc**, then **F6**, or click **6 Weather**. **HURRICANE EYEWALL** starts the aircraft in the
high-wind ring. To see the eye and the surrounding wall from inside, use the
`hurricane-eye` showcase. **SYNTH AWC/NWP** exercises the observation and
forecast blending code with a built-in, repeatable feed.

In a hurricane, the wind speed control changes the peak wind in the eyewall.
The local wind still depends on your position in the storm. Editing the weather
during a live or synthetic feed starts a **CUSTOM** scenario from the current
surface conditions and dominant cloud layer. Select **LIVE WX** or **SYNTH AWC/NWP**
again to resume updates.

```sh
cargo run -p simulate-app --release -- --weather-showcase hurricane-eye
cargo run -p simulate-app --release -- --weather-showcase distant-thunderstorm
cargo run -p simulate-app --release -- --weather-preset hurricane
cargo run -p simulate-app --release -- --weather-preset synthetic
cargo run -p simulate-app --release -- --live-wx
```

**LIVE WX** requests METARs from the [Aviation Weather Center](https://aviationweather.gov/data/api/).
It sends a bounding box around the simulated aircraft, rounded to a tenth
of a degree, and splits the request at the date line. The app selects the
nearest valid report within 90 km, less than two hours old, allowing up to
five minutes of clock skew. The briefing shows the station, observation
time in UTC and original METAR. **SYNC QNH** sets the altimeter from the
active weather.

- The host checks freshness against wall time. **EVOLVE ON** refreshes
  every five minutes, sooner when more than 45 km from the station.
  The app waits at least a minute between attempts.
- **EVOLVE OFF** holds the last accepted report within its time and distance
  limits. Rain, waves and lightning follow simulation time. Pausing stops
  their motion.
- **CACHED** means a refresh failed and the previous report remains valid.
  **SIMULATED** means the local weather is in use. Switching off **LIVE WX**
  restores the previous weather. Selecting another preset drops pending work.
- A surface report supplies local pressure, wind, temperature, visibility,
  cloud bases and precipitation when provided. The model estimates vertical
  profiles and cloud thickness. Hurricane tracks, radar and numerical forecasts
  remain simulated. Use the offline sources for deterministic replay.

The desktop client fetches observations in a worker. Browser builds use the
same-origin path `/api/data/metar` because the AWC API disallows cross-origin
requests. `trunk serve` uses the proxy in `apps/simulate-app/Trunk.toml`.
For deployment, route GET requests for that path with their query string to
`https://aviationweather.gov/api/data/metar`. A static build without a relay
continues to support simulated weather.

## 1. Architecture & 4D Atmospheric Engine

`WeatherWorld` (`crates/sim-weather/src/lib.rs`) implements both `AtmosphereField` and `CloudField` for Earth (and `PlanetaryAtmosphereSpec` for non-Earth bodies such as Mars, Venus, and Titan):

- **4D Spatial-Temporal Synthesis**: Temperature, dewpoint, QNH/sea-level pressure, hypsometric geopotential, pressure/density altitude, ISA deviation, 3D winds aloft, gusts, visibility, precipitation phase/rate, NEXRAD reflectivity (`dBZ`), lightning strike cells, and up to four distinct cloud layers (`CloudField::sample_layers`) vary continuously with latitude, longitude, MSL altitude, and UTC time.
- **Convective & Mesoscale Hazard Kernels**: Dedicated analytical kernels model single-cell and multicell thunderstorms, wet and dry microbursts (radial outflow + downburst core), squall lines, tropical cyclones/hurricanes (eyewall + spiral rainbands), frontal transitions, and blowing dust/haboobs.
- **Earth + Planetary Extensibility**: Planetary atmospheric gas constants, molar mass, surface pressure, scale height, optical extinction, and cloud scattering parameters are parameterized cleanly via `PlanetaryAtmosphereSpec`, enabling future atmospheres beyond Earth on the same trait boundary.

## 2. Offline Gateway Schemas (AWC / NOTAMs / NEXRAD / NWP)

The following formats can be parsed and blended locally by `sim-weather`. The HTTP client supplies only METARs.

- **Aviation Weather Center (AWC)**: Typed METAR, TAF, SIGMET/AIRMET, and PIREP observation and forecast structures, plus synthetic live METAR generation for briefing and HUD/EFB displays.
- **FAA NOTAMs & Runway Surface Condition (ICAO GRF/RCR)**: NOTAM hazard volumes and runway contamination codes (`RunwaySurfaceCondition`, RCR `0–6`, braking-action multipliers, standing water/slush/compact snow/ice).
- **NEXRAD / MRMS**: Composite radar reflectivity grids (`dBZ`) driving precipitation core density, rain/hail attenuation, and convective turbulence/icing severity.
- **60-Layer NWP Forecast Cubes**: Multi-level vertical sounding cubes (altitude, temperature, dewpoint, U/V/W wind vectors, cloud liquid water, ice water, and eddy dissipation rate) supporting temporal interpolation between model cycles (on par with or beyond high-resolution multi-model soundings).

## 3. Flight Physics & Sensor Coupling

Weather affects every layer of flight dynamics (`crates/sim-core/src/weather.rs`, `crates/sim-core/src/turbulence.rs`) and onboard instrumentation (`apps/simulate-app`):

- **Barometric Altimetry & Performance**: True pressure/density altitude and ISA deviation drive aerodynamic density scaling, engine thrust/power lapse, and pitot-static altimeter error when aircraft Kollsman QNH differs from local sea-level pressure.
- **3D Winds Aloft & Dead Reckoning**: `sim-weather` provides full 3D NED wind vectors plus wind-triangle dead reckoning (true heading, TAS, WCA, magnetic/true track, groundspeed, and crosswind/headwind components).
- **MIL-HDBK-1797 Dryden Turbulence**: Continuous velocity and angular-rate gusts scaled by altitude AGL, airspeed, and spatial Eddy Dissipation Rate (`EDR`).
- **Structural, Propeller, Carburetor & Pitot/Static Icing**: Supercooled liquid water (`SLW`) and Supercooled Large Droplet (`SLD`) regimes accumulate ice as a function of LWC, droplet spectrum, ambient/ram temperature rise, and active `AntiIceControls` (`pitot_heat`, `carb_heat`, `airframe_deice`, `prop_deice`, `windshield_heat`), degrading lift/drag/propeller thrust/engine power and blocking unheated pitot/static air-data ports in `OnboardSensorBus`.
- **Contaminated Runway Friction**: GRF/RCR states reduce tire-to-runway braking and cornering friction during takeoff and rollout.

## 4. Clouds, terrain and water

`SkyRig` assembles the camera's `WeatherRenderFrame` and the surface conditions.
`TruthSky` sends both to `sim-maplibre`. The aircraft's relative airflow drives
precipitation. The 10 m wind drives the sea state, so changing airspeed does
not change the waves.

1. The terrain loader separates the physical elevation field from the imagery
   drape. Ocean polygons lift submerged imagery to sea level while preserving
   islands. Inland water uses resident elevation samples. Missing elevations
   defer the lake surface until terrain is available. Where resampling creates
   adjacent elevation spikes and pits in otherwise flat coastal tiles, the
   loader inpaints the pair from the local terrain before publishing the DEM.
2. The HDR sky pass applies atmospheric scattering, terrain shading and cloud
   shadows. The water pass combines the draped colour below the surface with
   animated wave slopes, sky and terrain reflections, sun glitter and foam.
   Near the mapped shoreline, bright warm sand can show through the swash.
   These shallow colours come from imagery and do not measure water depth.
   Tile clipping edges do not count as beaches.
3. The volume pass marches only intervals that can contain clouds. It samples
   ordinary decks, sheared cells and the rotating eyewall separately.
   Terrain, water and the visible clouds share the same density field for
   shadows. The previous frame is reprojected using the sampled cloud depth.
   A large camera jump, time reversal or abrupt weather change rejects history.
   Lightning uses the same extinction as the cloud but its light is added after
   reprojection so a brief pulse leaves no trail in neighbouring clouds.
4. The post pass combines clouds with the scene using depth, then applies
   shafts, bloom and exposure. Views without the HDR atmosphere keep the
   standalone weather shader. Depth-tested precipitation and windshield
   optics remain separate so they can respond to cockpit equipment.

The briefing and local dimming include the cloud contribution of nearby cells
and the eyewall. Only horizontally extensive decks go into the deck list.
This keeps a clear eye open and prevents distant storms from covering the
whole sky.

### Rendering checks

Run the GPU audit from the repository root. It uses real scenery, which
requires tile access or an existing cache, and writes PNGs under
`target/visual-audit/<run-name>`. With no scene list it renders all fixed
cases and a short moving flight. Only the explicit `live` scene calls AWC.
The `observed` scene uses a fixed rainy METAR through the same acceptance path.

```sh
./scripts/verify-flight-weather.sh coast-check lagoon,beach,surf,lake,sunset-reef
./scripts/verify-flight-weather.sh banks lake-low,fjord,inlet 480
./scripts/verify-flight-weather.sh storm-check cumulus,compact,motion,storm,anvil,eye,eyewall,hurricane-orbit
./scripts/verify-flight-weather.sh sources observed,synthetic,live
./scripts/verify-flight-weather.sh drape lagoon,beach 180 terrain
SIMULATE_VERIFY_SEQUENCE=150 ./scripts/verify-flight-weather.sh flyby beach,cumulus 180
```

The audit flags a view that still has pending imagery or only a global
elevation fallback. The third argument caps the number of frames per view.
Allow up to 480 on a cold tile cache. The optional
`terrain` argument disables the vector water mesh to inspect the drape.
The `live` check fails if no usable report arrives, even when the simulator
can continue with the local weather.

For a motion check, set `SIMULATE_VERIFY_SEQUENCE` to 1–600 frames. After
each still, the flight advances at 30 simulation steps per second and saves
numbered PNGs such as `beach-0000.png`. Play them at 30 fps to check the
wave reflections and cloud reprojection. The five-second example writes
about 150 MB per view, so select just the scenes you want to record.

## 5. Cockpit Controls, Icing Presets & Weather Showcases

Inside `apps/simulate-app` (`apps/simulate-app/src/weather_rig.rs`, `apps/simulate-app/src/esc_menu/view/weather_tab.rs`, and `apps/simulate-app/src/weather_rig/startup/`):

- **Flight Hub (`Esc` → `6 WEATHER` or `F6`)**:
  - 10 curated presets (`CLEAR ISA`, `FAIR CUMULUS`, `HOT HUMID HAZE`, `GUSTY CROSSWIND`, `OVERCAST RAIN`, `LOW IFR FOG`, `WINTER ICING`, `THUNDER SQUALL`, `HURRICANE EYEWALL`, `SYNTH AWC/NWP`).
  - **LIVE WX** and **EVOLVE** toggles, **Sync QNH**, interactive environmental steppers, live METAR readout, winds aloft & dead-reckoning triangle, runway GRF/RCR status, ice accretion readout, and anti-ice / equipment-gated wiper / Clear View switches.
- **Cockpit Hotkeys**: `;` cycles weather presets, `'` synchronizes QNH, and `` ` `` toggles anti-ice systems.
- **CLI Icing Failure Presets (`--icing-case <slug>`, `--list-icing-cases`)**:
  - `pitot-static-blocked`, `pitot-zero-drop`, `severe-airframe-sld`, `carb-ice-power-loss`, `icy-runway-braking`.
- **CLI Weather Showcases & Optical Controls (`--weather-showcase <slug>`, `--list-weather-showcases`)**:
  - Showcases: `fair-cumulus`, `distant-thunderstorm`, `hurricane-eye`, `ifr-day-snow-approach`, `ifr-day-snow-breakout`, `ifr-night-snow-approach`, `ifr-night-breakout`.
  - Combinable flags: `--vehicle <c172s|c172p|p38g|tu-160|tu-95ms|x500>`, `--sky-mode <auto|noon|dawn|dusk|night>`, `--wiper <off|int|slow|fast>` (ignored on airframes without wipers), `--clear-view`, `--rain-repellent`, `--render-weather-showcase <dir>` (which also captures the four-regime speed progression `rain_c172_idle_ramp.png`, `rain_c172_mid_throttle_breakaway.png`, `rain_c172_full_throttle_propwash.png`, `rain_takeoff_roll_65kt.png`, and `rain_climb_125kt_heavy.png`), plus direct numeric overrides (`--weather-preset`, `--oat-c`, `--visibility-m`, `--wing-ice-mm`, `--prop-ice`, `--carb-ice`, `--pitot-block`, `--static-block`, `--windshield-frost`, `--windshield-glaze`, `--windshield-wetness`, `--pitot-zero`, `--on-ground`).
