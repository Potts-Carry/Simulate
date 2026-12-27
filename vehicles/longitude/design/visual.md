# Citation Longitude visual model

The model is generated. `tools/shape.py` holds the exterior, `tools/cockpit.py` the
flight deck and cabin, and `tools/airframe.py` writes `usd/longitude_airframe.usda` from
them. No photograph, mesh or texture is shipped or copied. Sources, photograph licences and
every estimate are in [sources.json](sources.json).

To rebuild the package with Python 3, which needs no other software:

```sh
python3 vehicles/longitude/tools/flight_model.py
python3 vehicles/longitude/tools/airframe.py
python3 vehicles/longitude/tools/package.py
```

## Exterior

Drawn length, span, height, wing area and mean chord match the type certificate data sheet
to 2 cm and 0.01 m². Shapes between those dimensions were judged from photographs, not
surveyed. The livery is a plain white demonstrator without a registration or an operator's
marks.

The landing gear moves with the flight model's gear position. The wheels do not turn, and
the struts do not compress. The nose-gear drag brace folds by itself, so it leaves the leg
while the gear travels.

## Flight deck

The arrangement and the proportions of the units follow published photographs. All positions and sizes are
estimates. The control wheels, pedals, thrust levers, flap handle, gear handle and tiller
move with the controls. The speedbrake handle is fixed.

Eleven screens stand ready for avionics. A host draws one with
`TruthSceneMap::redraw_ownship_screen(name, size, picture)`:

| Name | Unit | Size (m) | Picture (px) |
|---|---|---|---|
| `pfd_left`, `mfd_center`, `pfd_right` | main displays | 0.3024 × 0.189 | 1152 × 720 |
| `standby` | standby display | 0.065 × 0.065 | 720 × 720 |
| `controller_pedestal_left`, `controller_pedestal_right` | pedestal touch controllers | 0.099 × 0.132 | 540 × 720 |
| `controller_outboard_left`, `controller_outboard_right` | outboard touch controllers | 0.099 × 0.132 | 540 × 720 |
| `guidance_panel` | flight guidance panel | 0.420 × 0.072 | 1400 × 240 |
| `pfd_controller_left`, `pfd_controller_right` | display controllers | 0.150 × 0.051 | 1000 × 340 |

Picture sizes are set in `PIXELS` in `tools/cockpit.py`. Any size works, such as 1920 × 1200
for a main display, at the cost of graphics memory.

**None of them shows avionics yet.** They are dark until an avionics suite draws them. Until
then the head-up and glass overlays give the flight data.

## Keys and knobs for avionics

[controls.json](../cockpit/controls.json) says where the keys and knobs of the avionics are.
`tools/controls.py` writes it, and draws the caps and knobs with their engraved lettering. The
controls come with the avionics. Without them everything is drawn but stands still.

Which controls there are was read from three published photographs, listed in
[sources.json](sources.json). Their places and sizes are estimates.

- `controller_pedestal_left`, `controller_pedestal_right`, `controller_outboard_left` and
  `controller_outboard_right`: the stick `joystick`, which also turns, the knob `middle_knob`,
  and the double knob `right_outer` and `right_inner`.
- `guidance_panel`: the knobs `course_left`, `speed`, `heading`, `altitude` and `course_right`,
  and the wheel `pitch_wheel`, which counts up when its front is rolled down, towards UP.
- `pfd_controller_left` and `pfd_controller_right`: the stick `range`, which also turns, the
  double knob `pfd_outer` and `pfd_inner`, and the knob `baro`.
- `standby`: the knob `baro`, and the key `menu` beneath the picture.

Each of them but the outer rings and the wheel can also be pushed. The push is a key of its own,
such as `heading_push`. The sticks are tilted by the keys `joystick_up`, `joystick_down`,
`joystick_left` and `joystick_right`, and `pan_up`, `pan_down`, `pan_left` and `pan_right`.

Where the photographs differ from guides to other aircraft with similar avionics, they win:

- The guidance panel has no key for the yaw damper.
- The main displays have neither softkeys nor knobs.

That the display knob is double is not clear in them and was taken from such a guide.

The other keys stand on a picture, which is for lamps alone. Pixels count from its top left
corner, at the picture sizes above.

`guidance_panel`, with `speed_fms` and `speed_man` on the two words beside the speed knob. The
photographs show lamps at 412, 92 beside SPD and at 590, 120 beside `cpl`:

| Key | Middle (px) | Size (px) |
|---|---|---|
| `fd_left` | 94, 42 | 57 × 40 |
| `vs` | 267, 42 | 57 × 40 |
| `vnav` | 389, 42 | 57 × 40 |
| `flc` | 512, 42 | 57 × 40 |
| `ap` | 636, 42 | 57 × 40 |
| `cpl` | 636, 120 | 57 × 40 |
| `nav` | 759, 42 | 57 × 40 |
| `hdg` | 883, 42 | 57 × 40 |
| `appr` | 1007, 42 | 57 × 40 |
| `alt` | 1130, 42 | 57 × 40 |
| `fd_right` | 1305, 42 | 57 × 40 |
| `bank` | 759, 198 | 57 × 40 |
| `bc` | 1005, 198 | 57 × 40 |
| `speed_fms` | 423, 113 | 63 × 21 |
| `speed_man` | 490, 113 | 63 × 21 |

`pfd_controller_left` and `pfd_controller_right`:

| Key | Middle (px) | Size (px) |
|---|---|---|
| `clr` | 300, 70 | 103 × 77 |
| `ent` | 307, 272 | 103 × 77 |
| `direct_to` | 570, 70 | 103 × 77 |
| `fpl` | 577, 272 | 103 × 77 |
| `com_nav` | 720, 70 | 103 × 77 |
| `proc` | 730, 272 | 103 × 77 |
