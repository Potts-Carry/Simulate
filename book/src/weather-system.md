# Atmospheric & Weather System

The flight model, weather briefing and renderer all sample the same `WeatherWorld`.
Weather runs offline by default. Use presets for repeatable conditions, or opt in to
current station observations in the Flight Hub.

## Choosing a weather source

Press **Esc**, then **F6**, or click **6 Weather**. **HURRICANE EYEWALL** places
the high-wind ring at the aircraft's current position. Selecting it in flight
changes the wind immediately. A sudden change in airspeed can upset the
aircraft when you resume. Adjust the peak wind while paused, or use the
`hurricane-eye` showcase to start inside the calmer eye and see the wall.
Local wind depends on your position in the storm.

**SYNTH AWC/NWP** exercises the observation and forecast blending code with
a built-in, repeatable feed. Editing the weather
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

### From terrain tiles to a frame

1. The scenery loader keeps separate elevations for flight and for draping
   imagery. On the render copy it brings the sea surface to zero, preserves
   islands and grades the bank in metres near mapped shorelines. The slope
   changes more gradually on sand than at a cliff. Lakes wait for resident
   elevation samples. Missing data must never put an alpine lake at sea level.
2. The water tile manager extracts land cover and real shoreline segments
   from the same vector tiles. Polygon holes survive rasterization. A tile's
   clipping boundary cannot generate surf. Each detailed view keeps a
   two-by-two ring of material tiles. Only changed cells need uploading.
3. The landscape pass places trees and outcrops in stable geographic cells
   where both land cover and terrain are available. It draws into terrain
   depth before atmospheric scattering. A local light-space depth map lets
   relief and nearby trees cast shadows on both the bank and the water.
   Compact views skip the landscape geometry and its shadow map.
4. For low passes, the GPU draws segments from neighbouring tiles into a
   768 × 768 distance field centred on the camera. Each texel covers two
   metres. Minimum blending finds the nearest sea, lake, beach and harbour
   edges independently out to 80 m. The field fades into distances from
   the water mesh at altitude and at the edges of the local window.
5. The HDR sky pass shades terrain and projects cloud shadows. The water
   pass uses that image for refraction and screen-space reflections. It
   reprojects the last complete cloud frame for reflected light and falls
   back to the current sky and cloud field when the view has changed.
   Each unresolved wave slope spreads that reflection over a patch of
   sky. For ordinary decks the fallback estimates the size of the patch
   at cloud height. Small patches sample the local cloud shape. As the
   waves steepen or the angle becomes shallower, larger patches approach
   the mean cover. Towers and eyewalls retain the full storm shadow test.
   On a low pass the local mask identifies the reflecting water polygon.
   A virtual camera below its level draws the lit, opaque parts of the
   aircraft into a 192 × 192 texture. It shares the pose, materials and
   shadow map with the direct view. The water shader projects the wave
   reflection ray into that texture. Compact views, dry ground and
   out-of-frame reflections skip this draw.
6. The volume pass intersects the ray with decks, sheared cells, the
   eyewall and the shallow clouds inside the eye. A grazing ray can miss
   a bright cloud edge at the midpoint of a long step. A wider occupancy
   test triggers shorter steps there. At high quality, nearby deck edges
   target four samples per interval, increasing the usual target of three.
   Only sampled condensate contributes to opacity. The renderer shades
   its optical centroid.
   During 16 consecutive checkerboard frames, each pixel gets eight
   direct samples, one in each eighth of the step. This keeps a bright
   rim from favouring the same pixels on every pass.
   The GPU has specialized versions of the same shader for one stratiform
   deck, one cumuliform deck or an isolated cyclone. The cyclone version
   retains the low clouds inside the eye. All versions integrate cirrus
   separately. The renderer picks the pipeline from the current packed
   weather for each camera. A new cell or a second deck switches the
   camera to the general version on its first frame.
7. Reprojection follows cloud motion and camera rotation. A bounded cubic
   filter preserves detail on moving edges. It falls back to bilinear
   filtering near foreground occluders. The renderer recovers some
   contrast lost to spatial averaging from the last resolved frame.
   It limits all four channels together at the first neighbourhood
   bound and skips this correction around foreground silhouettes.
   When a nearby wisp clears, a distant cloud can have almost no apparent
   motion. Translation limits how long the old wisp persists, even on a
   straight approach. Pure camera rotation leaves this limit inactive.
   Camera jumps, quality changes, time reversal and abrupt weather
   changes invalidate history. Lightning follows cloud
   extinction and is added after reprojection to avoid trails.
8. The post pass composites clouds against scene depth and applies light
   shafts, bloom and exposure. Precipitation and windshield optics remain
   separate so they can respond to cockpit equipment. Views without the
   HDR atmosphere keep the standalone weather shader.

### How local conditions change the picture

The Earth sky pass measures a terrain pixel from neighbouring positions
reconstructed from depth. It fades procedural detail along the longest
span and skips unresolved noise samples. A dark photograph of mapped
bare rock can gain up to 24% in linear RGB when the underlying slope
faces the sun and both terrain and cloud shadows are clear. The gain
preserves channel ratios. Snow, vegetation, shorelines and uncertain
surfaces are excluded. The original photograph still drives classification
and the HDR alpha signal for seabed, breakers and exposed sand. The
dedicated optical camera bypasses this pass.

The three wave spectra span long swell through capillary waves. As a wave
becomes smaller than a pixel, its energy broadens reflections and sun glitter.
The grazing filter follows the long axis of the projected pixel and fades
to a central sample as the footprint becomes circular. Both reads of the
8 m cascade stop when its resolved weight reaches zero. Compression
at the crest generates foam that drifts with the local wind. Nearby land
shelters a bay from swell. The shoreline normal steers the breakers, and
the same distance field darkens wet sand. Within 350 m of exposed coasts,
short sprays rise with the breaking wave and drift downwind under gravity.
The GPU evaluates each trajectory from simulation time and a fixed shoreline
sample, so both eyes see the same spray and a paused scene stays still.
Harbours, sheltered banks and dry sand suppress the effect. Near
mapped quays the shader also suppresses the seabed estimate so bright
crane booms in a photograph cannot create turquoise patches in the water.

Rain raises rings on smooth water.
Shallow colour and light patterns use the draped imagery. They are visual
estimates and cannot be used to measure depth or determine ground contact.

The briefing and METAR sample the whole column, including cells and the
eyewall. The water uses column cover even when the aircraft is above the
cloud tops. In-cloud haze and aircraft lighting depend on observer height.
A cloud sample below a ridge cannot cast a shadow on it.

A stable deck has a broad condensation boundary and a gently rolling
top. Inside it, visibility can resemble dense fog, as in the
[WMO observations of stratocumulus from aircraft](https://cloudatlas.wmo.int/en/stratocumulus-stratiformis-occur-sheet-layer-detached-elements.html).
[Growing cumulus](https://cloudatlas.wmo.int/en/definition-cumulus-cu.html)
has distinct lobes and shaded folds. The renderer limits the water content
of fine wisps that mix with dry air. It filters detail as the sampling
footprint widens and over the last few metres before cloud entry.
For fair-weather cumulus the GPU test uses mean opacity
over the sky as a proxy for cover, giving each solid angle the same
weight. A vertical view from above sees more gaps between the columns.

A cyclone carries its own shallow cloud field. Its `eye_cloud_cover` sets
the central column cover from 0 to 1. When the field is omitted, the eye
stays clear of this low layer. The hurricane preset uses 0.58 and the
`hurricane-eye` showcase uses 0.75. The simulated layer spans 450–1,850 m
MSL and fades between 0.48 and 0.78 times the radius of maximum winds.
The weather model and renderer use the same taper. The layer moves with
the storm, leaves the sky open above the inversion and occupies no
regional deck slot. The sloping wall and upper ice outflow remain
visible above it. The extent of the ice shield varies with the moisture
in the feeder bands. The low layer is a simplified representation of
the variable clouds observed in
[airborne lidar surveys of tropical cyclone eyes](https://agupubs.onlinelibrary.wiley.com/doi/full/10.1029/2024GL108515).

The low clouds and the wall follow the [observed structure of a tropical
cyclone](https://journals.ametsoc.org/view/journals/mwre/138/2/2009mwr2989.1.xml).
Moisture controls where the shallow layer forms. Small billows cluster
under a common cap. In the wall, liquid water gives way to a less opaque
ice shield. Wind stretches thin ice along the rim and out over the
rainbands. The renderer limits the sideways displacement of distant
convective towers as their altitude increases. This keeps the towers
distinct beneath the spreading ice. The model is procedural, with no
radar or satellite reconstruction of a specific storm.

Thunderstorms stay in sight to 400 km and a hurricane to 260 km past its outer
edge, although the ordinary cloud decks end after 92 km. `hurricane-far` looks
at a storm from 270 km. Its foot must fade into the haze at the horizon.

The renderer evaluates the shared density field for both the view and the
shadows on terrain and water. It subdivides long steps where they could
skip a dense cloud face. Each step receives light at the optical centroid
of its samples. Local shading follows the sun through the cloud. Inside
the eye, the opposite wall can block sunlight beyond the range of that
short ray. The lighting pass estimates how much of the beam reaches the
opening above the eye. A lit wall also returns diffuse light to the low
clouds beside it. From above, the sunlit canopy receives no extra glow
from this approximation. Compare the light on opposite sides of the
[eye of Melissa from a NOAA aircraft](https://www.omao.noaa.gov/omao/news-media/article/noaa-hurricane-hunters-collect-data-hurricane-melissa)
and the [outflow over Isabel from orbit](https://science.nasa.gov/earth/earth-observatory/hurricane-isabel-12120/).

### Rendering checks

Run the GPU audit from the repository root. It uses real scenery, which
requires tile access or an existing cache, and writes PNGs under
`target/visual-audit/<run-name>`. With no scene list it renders all fixed
cases and a short moving flight. Only explicit `live` and `live-climb`
requests call AWC. The `observed` scene and `metar-climb` track use a fixed
rainy METAR through the same acceptance path.

```sh
./scripts/verify-flight-weather.sh coast-check lagoon,beach,surf,lake,sunset-reef
./scripts/verify-flight-weather.sh banks lake-low,fjord,inlet 480
./scripts/verify-flight-weather.sh shore tide,breakers,headland,makena,harbor,channel
./scripts/verify-flight-weather.sh wind swell,spray,rollers,spindrift,gale,monsoon
./scripts/verify-flight-weather.sh mirrors glass,mirror-bay,lake-calm,lake-rain
./scripts/verify-flight-weather.sh mountains cloud-mirror,timber,alpine,arete,aletsch,last-light
./scripts/verify-flight-weather.sh storm-check cumulus,compact,motion,storm,anvil,eye,eyewall,hurricane-orbit,hurricane-far
./scripts/verify-flight-weather.sh sources observed,synthetic,live
./scripts/verify-flight-weather.sh drape lagoon,beach 180 terrain
SIMULATE_VERIFY_SEQUENCE=150 ./scripts/verify-flight-weather.sh flyby tide,lagoon-pass,cloud-flight,eye 180
```

Use the same resolution, quality, warmup and sequence length on both
sides of a visual comparison. The free camera follows a fixed track at
30 Hz. Check `eye-rim` for motion with a stationary camera and
`eye-tour` for the changing light on the wall during a pan. To isolate
sampling noise at a problem frame, set `SIMULATE_VERIFY_HOLD_AT` to its
zero-based index. The camera and weather freeze there for 64 frames.

```sh
SIMULATE_VERIFY_SIZE=1920x1080 SIMULATE_VERIFY_SEQUENCE=300 \
  ./scripts/verify-flight-weather.sh transits cloud-pass,sunset-pass,eye-tour,eye-rim 48
SIMULATE_VERIFY_SIZE=1920x1080 SIMULATE_VERIFY_SEQUENCE=300 SIMULATE_VERIFY_HOLD_AT=17 \
  ./scripts/verify-flight-weather.sh edge cloud-pass 36
SIMULATE_VERIFY_SIZE=960x540 SIMULATE_VERIFY_SEQUENCE=64 \
  ./scripts/verify-flight-weather.sh steady cloud-hold 36
SIMULATE_VERIFY_SIZE=960x540 SIMULATE_VERIFY_SEQUENCE=31 \
  ./scripts/verify-flight-weather.sh yaw cloud-turn 36
SIMULATE_VERIFY_SEQUENCE=240 \
  ./scripts/verify-flight-weather.sh station metar-climb,live-climb 48
```

The audit flags a view that still has pending imagery or only a global
elevation fallback. The third argument caps the number of frames per view.
Allow up to 480 on a cold tile cache. The optional
`terrain` argument disables the vector water mesh to inspect the drape.
Both live checks fail if no usable report arrives, even when the simulator
can continue with local weather. They save the station response to
`live.txt` and `live-climb.txt` respectively. The live camera climbs from
100 to 2,540 m MSL. The fixed climb starts at 490 m and reaches the same
height. Both use the same sun and heading. The actual report determines
whether the live camera crosses a deck. METAR supplies the cloud base and
cover. The simulator estimates thickness by cloud type.

To inspect a sunlit cumulus flank, use the two free-camera tracks below.
Both start at 680 m MSL looking up 10° through a 1,100–2,800 m deck near
Dover. The side lighting reveals horizontal bands across the 3–12 km flank.
The scene names select High and Compact explicitly, even when
`SIMULATE_VERIFY_COMPACT` is set. The third argument sets a fixed warmup.

```sh
./scripts/verify-flight-weather.sh flank flank-high,flank-compact 64
SIMULATE_VERIFY_SEQUENCE=120 ./scripts/verify-flight-weather.sh flank-turn flank-high,flank-compact 64
SIMULATE_PROFILE_FRAMES=120 SIMULATE_PROFILE_LATENCY=1 \
  ./scripts/verify-flight-weather.sh flank-cost flank-high,flank-compact 64
```

Compare `flank-high-0000.png` and `flank-compact-0000.png` at native size.
In the 120-frame sequence, frames 0–30 hold the camera still. Each
`<scene>-rms.txt` reports RMS change in 8-bit luma between consecutive
held frames. Weather and sunlight stay fixed as the camera then moves
135 m, turns 9°, pitches up 2° and banks 14°. Watch the outline for
shimmer and trails. The profile follows the same track and saves only
the final image, outside the timed loop.

To measure moving flight on the local GPU, run a release profile with a
fixed warmup. Use a fresh output name for each comparison. Set
`SIMULATE_VERIFY_SIZE=1920x1080` to test a larger target. The default
is 1280×720. The target, scene, HUD, EFB and compositor all use the
requested pixel dimensions.

```sh
SIMULATE_VERIFY_COCKPIT=1 SIMULATE_PROFILE_FRAMES=180 \
  ./scripts/verify-flight-weather.sh cockpit tide,swell,cumulus,observed,day,eye 90
SIMULATE_VERIFY_COCKPIT=1 SIMULATE_VERIFY_SEQUENCE=25 SIMULATE_VERIFY_PAN_DEG=55 \
  ./scripts/verify-flight-weather.sh pan swell,cumulus 90
```

The profile saves `<scene>-profile.txt` and `<scene>-timings.csv` next
to the still and the last moving frame. The mean includes the final GPU
wait and excludes image encoding. The percentiles measure submission
time, which can include queue backpressure. Set `SIMULATE_PROFILE_LATENCY=1`
to wait after each frame and measure serialized frame latency. Compare
only matching modes, devices, views, warmups and scenery caches. A headless
profile excludes window presentation and display refresh limits.

With stable history the cloud pass traces alternating samples each frame.
It traces both sets at depth discontinuities and on rapid camera moves,
flashes and invalid history. The water pass uses a temporary mask of the
opaque cockpit to skip hidden shading. The pan sequence turns through both
sides of the windscreen while keeping the aircraft and sunlight on the
same path.

For a motion check, set `SIMULATE_VERIFY_SEQUENCE` to 1–600 frames. After
each still, the flight advances at 30 simulation steps per second and saves
numbered PNGs such as `tide-0000.png`. Play them at 30 fps to check the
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
