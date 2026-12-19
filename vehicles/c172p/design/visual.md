# 172P visual model

## Configuration and ownership

Both 172P liveries share the same 1982–1987 Cessna 172P Skyhawk II / Reims F172P
bare-wheel airframe.

- Default tail: **D-ECJB**, 1987 Reims/Cessna F172P Skyhawk II, c/n `F17202087`,
  Aero-Club Hamburg e.V. (Uetersen EDHE), preserved at Deutsches Technikmuseum
  Berlin. Vestal White base coat with Signal Red and Crimson Skyhawk II
  cheatlines, West German Bundesflagge fin flash, and 30 cm LuftVZO / ICAO
  Annex 7 upright black registration.
- Second tail: **N53295**, 1982 Cessna 172P Skyhawk II, s/n `17274810`, factory
  Vestal White with Royal Blue and Sky Blue cheatlines and 12-inch slanted
  FAA registration.
- The generic BSD-3-Clause `usd/c172.usdc` stays shared with traffic and the
  172S and is never modified. The 172P variant mounts `usd/c172p_detail.usdc`
  as a sublayer of `usd/c172p_airframe.usda`; each tail root (`d_ecjb.usda`
  and `n53295.usda`) composes its livery layer and sets the engraved panel
  registration placard (`D-ECJB` / `N53295`).

## 1982–1987 C172P / Reims F172P cockpit and panel architecture

The 172P is powered by the carbureted 160 BHP Lycoming O-320-D2J (2,700 RPM
redline, Marvel-Schebler MA-4SPA carburetor, standard 21.5 US gal/side wing
tanks, 30° maximum Fowler-slotted flap travel introduced on the 172P). The
instrument panel represents a period-authentic 1982–1987 Skyhawk II analog
cockpit rather than a later fuel-injected 172S:

- **Shared instrument pack**: `instruments/ga-analog-six-pack/instruments.json`
  owns the twelve calibrated gauge cases, scales, units, and MS33558 typeface
  (0–3,500 RPM tachometer with 2,100–2,700 RPM green arc and 2,700 RPM redline
  matching the O-320-D2J). The [172P installation](analog_panel.json) adds
  layered Indicate plates (`pictorial-attitude` with 0.73 aperture,
  `slaved-hsi` on `NAV1`, `turn-coordinator`, plus `vor-ils` on `NAV1` and
  `vor-loc` on `NAV2`) for 14 live 3D dials and 2 live NAV radio readouts.
- **1980s C172P powerplant and flap hardware**:
  - **Carburetor heat (`CARB HEAT`)** push-pull knob immediately left of the
    throttle (absent on the fuel-injected 172S).
  - **Manual engine primer (`PRIMER`)** knurled plunger beside the keyed
    magneto/starter switch on the lower-left subpanel.
  - **Throttle** (push-pull with knurled friction-lock nut, `throttle_left`)
    and **Mixture** (fluted red vernier push-pull knob, `mixture_left`).
  - **Split-flap preselector (`FLAPS 0 / 10 / 20 / 30`)**: white airfoil-shaped
    preselector lever in a four-detent notched quadrant reflecting the 172P's
    30° flap limit (`flap_selector`).
  - **Vintage 1980s avionics stack**: top audio panel with O/M/I marker-beacon
    jewels and toggle selectors, twin live NAV/COM heads (`NAV1` / `NAV2`) with
    dual-concentric knurled MHz/kHz tuning knobs and transfer buttons, vintage
    ADF receiver, KT-76A / RT-359A transponder with four mechanical squawk
    selector knobs and reply lamp, and lower DME tray.
  - **Center pedestal and floor**: sculpted trim pedestal with knurled elevator
    trim wheel and `ELEV TRIM` takeoff-band indicator (`trim_elevator`), floor
    rotary fuel selector (`LEFT / BOTH / RIGHT`), and handheld mic hanger.
- **Smooth glare shield and fascia curvature**: The upper panel arch, Royalite
  fascia, padded vinyl glare shield, and rolled front brow lip are faired via
  cubic Hermite interpolation to 65 spanwise stations (64 spanwise segments)
  and 12 chordwise stations along Y, eliminating polyline faceting while
  terminating cleanly at `Y = 0.868 m` inside the contoured windscreen sill so
  no geometry pierces the outer cowl apron.
- **Daylight interior adaptation and moulded grain**: `sim:enclosedCabin = true`
  enables interior indirect daylight adaptation while preserving direct-sun
  shadow maps. `sim:grainPitchM` supplies physical moulded grain on the painted
  panel, instrument insert, vinyl brow, oatmeal door trim, leather bolsters,
  woven fabric inserts, and control yokes; neutral clay staging clears
  `sim:grainPitchM` independently of material colour overrides.
- **Scope limits**: Exact historical avionics serial fits for `D-ECJB` (as
  configured in May 1987) and `N53295` (factory 1982 delivery) are represented
  by a standard period Skyhawk II IFR trainer layout. Upholstery weaves,
  subpanel fastener placement, and non-animated switches/breakers are visual
  estimates. The shared `ga-analog-six-pack` fuel gauge displays a 28-gallon
  scale while the 172P JSBSim FDM carries standard 21.5-gallon tanks (20.0 gal
  usable each).

## 1982–1987 C172P photorealistic exterior assemblies

All former raw `Cube` / `Cylinder` / `Cone` / `Sphere` primitives have been
eliminated from `usd/c172p_airframe.usda` and replaced by photo-referenced
sculpted geometry in `usd/c172p_detail.usdc`:

- **Lycoming O-320-D2J cowling, carb-air scoop, and port exhaust**: Rounded
  cowl shoulders joining seamlessly at `Y = 1.754 m` (hugging both `D-ECJB`
  and `N53295` nose cheatlines), twin rolled D-shaped cooling ducts with shaded
  baffle walls and cylinder fins, centered chin carburetor-air induction scoop
  with dark filter louvre mesh, starboard upper-cowl oil-dipstick access door,
  upper/lower cowl seams and Camloc fasteners, cowl grab handles, and a
  port-side beveled stainless O-320 exhaust stack with recessed heat shroud
  (distinct from the later IO-360 C172S starboard exhaust).
- **McCauley 1C160/DTM7557 75×57 propeller and spinner**: Mounted at POH
  station FS −38.4 (`Y = 2.08264 m`, `Z = 0.055 m`), 64-segment parabolic white
  spinner with dark backing plate and 10 screws, two twisted satin-black blades
  with white safety tips on a 57-inch constant-pitch helix, and scaled 75-inch
  (`0.9525 m` radius) spinning disc.
- **Bare 6.00-6 main and 5.00-5 nose landing gear**: Placed at exact POH
  stations (`FS -6.8` and `FS 58.2`, 65.0 in wheelbase, 50.25 in half-track,
  unloaded tire bottoms at `Z = -1.245 m` matching `fdm/c172p.xml` BOGEY
  contacts). Includes ribbed bare tires, dished split alloy wheel hubs with
  radial ventilation webs, flexing tubular main spring legs (`spring_left` /
  `spring_right`), rotating steel brake discs, non-spinning Cleveland hydraulic
  brake calipers with pistons, bleeders and fittings (`brake_left` /
  `brake_right`), telescoping white nose oleo barrel with wiper seal, chrome
  piston, cast-alloy nose fork (`nose_fork`), upper/lower scissor torque links,
  and horizontal hydraulic shimmy damper.
- **1980s antennas, lights, probes, and control-surface hardware**: Skin-fitted
  twin swept VHF roof whips with flared bases and 4 flange screws, dorsal
  stainless ELT whip on contoured teardrop base, fixed-fin VOR V-dipole with
  side boots and ferrules, sculpted belly transponder airfoil blade and
  streamlined marker-beacon canoe, aerodynamic wingtip nav/strobe housings and
  lenses, recessed left-wing landing/taxi light bay with twin chrome parabolic
  reflectors and clear acrylic cover, stall-warning inlet and vane, heated
  L-shaped pitot mast and stepped chrome probe, streamlined lift struts with
  flared cuffs, wing panel seams/inspection covers/fuel caps/tie-down eyes,
  chordwise flap/aileron pressings, sculpted static discharger wicks seated on
  trailing edges, rudder tail-light fairing, and articulated right-elevator
  `ElevatorTrimTab` with hinge knuckles and actuator horn/pushrod.

## References and provenance

Reference documents and archival photographs are external references only; no
photographs, traced logos, or photo textures enter the package.

| Source | Applicability and features used |
|---|---|
| Cessna 172P Skyhawk Information Manual (`D1220-13PH`, 1982), Fig. 1-1, Sec. 6 Equipment List, Sec. 7 Fig. 7-1 | 65.0 in wheelbase (nose FS −6.8, main FS 58.2), LEMAC FS 25.90, McCauley 75×57 prop arm FS −38.4, 160 BHP O-320-D2J, 30° max flap selector, carb heat left of throttle, manual primer beside ignition, standard Skyhawk II panel zones and placards. |
| FAA TCDS `3A12` (Model 172P) & EASA/DGAC TCDS `A4EU` (Reims F172P) | 2,400 lb MTOW, Lycoming O-320-D2J (2,700 RPM max), McCauley 1C160/DTM7557 75 in diameter / 57 in pitch, static RPM 2,280–2,400 RPM. |
| Lycoming O-320 Operator's Manual (`60297-30`) | 160 BHP sea-level full-throttle rating at 2,700 RPM, carbureted MA-4SPA induction, primer and carb-heat operating notes. |
| Deutsches Technikmuseum Berlin archival documentation of `D-ECJB` (`F17202087`, 1987) | Vestal White / Signal Red / Crimson Skyhawk II cheatlines, Bundesflagge fin flash, bare 6.00-6 main and 5.00-5 nose wheels, period twin swept VHF roof whips, dark-charcoal 1980s Skyhawk II cockpit trim. |
| 1982–1986 Cessna 172P Skyhawk II cockpit & exterior reference photographs (`N53295` factory scheme, contemporary F172P trainers) | Continuous curved vinyl glare shield with rolled front lip, recessed Royalite six-pack overlay, vintage Cessna/King avionics stack proportions, carb-heat/throttle/mixture row, slotted 0–30° flap lever, ram's-horn control yokes, oatmeal headliner and door reveals, wraparound curved windscreen and eyeball post vents. |

## Datums and checks

The USD frame is `+X` starboard, `+Y` forward, `+Z` up in metres. The JSBSim
flight model (`fdm/c172p.xml`) uses structural inches aft (`FS + 78.8787`),
right, and up.

| Element | Source and position |
|---|---|
| Wing datum (LEMAC) | FS 25.90 at `Y = 0.44942 m` on the unswept leading edge (`wing_structure`), fixing the firewall datum at `Y = 1.10728 m`. |
| Propeller disc | FS −38.4 (`Y = 2.08264 m`, thrust `Z = 0.055 m`), McCauley 1C160/DTM7557 75×57 in (`0.9525 m` radius). |
| Axles | FS −6.8 and 58.2 (65.0 in wheelbase), half-track 50.25 in (`1.27635 m`), unloaded tyre bottoms at `Z = -1.245 m`. |
| Pilot eye | Model `(-0.26, 0.10, 0.53) m`, shared across the C172 family camera contract. |

## Rebuild and inspect a change

Work from the Simulate repository root with `export CARGO_TARGET_DIR="$PWD/target"`:

```sh
set -e
export PYTHONDONTWRITEBYTECODE=1
export CARGO_TARGET_DIR="$PWD/target"
mkdir -p target
d=$(mktemp -d "$PWD/target/c172p-check.XXXXXX")
mkdir "$d/candidate"
cp -R vehicles/c172p/. "$d/candidate"
uv run --script vehicles/c172p/tools/build_detail.py "$d/candidate/usd/c172p_detail.usdc"
python3 vehicles/tools/syspack_rehash.py "$d/candidate"
uv run --script vehicles/c172p/tools/check_detail.py "$d/candidate" --clay "$d/clay"
uv run --script vehicles/c172p/tools/check_canopy.py "$d/candidate"

for pkg in clay candidate
do
  for tail in d-ecjb n53295
  do
    SIMULATE_C172P_PACKAGE="$d/$pkg" SIMULATE_C172P_TAIL="$tail" \
      SIMULATE_VERIFY_OUT="$d/$pkg-$tail" cargo test -p simulate-app \
      --bin simulate-app render_c172p_detail -- --ignored
  done
done
```

After visual review of both tails in neutral clay and lit PBR, copy the approved
`c172p_detail.usdc` into `vehicles/c172p/usd/c172p_detail.usdc`, rehash with
`python3 vehicles/tools/syspack_rehash.py vehicles/c172p`, verify
`python3 vehicles/tools/syspack_rehash.py --check`, and rebake `d_ecjb.ao` via
`cargo test -p sim-maplibre --lib regenerate_occlusion_tables -- --ignored` upon
landing on `main`.
