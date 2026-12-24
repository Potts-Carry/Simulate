# Light-aircraft instrument plates

Indicate owns the artwork and motion declarations in
`sets/indicate-instrument-analog/src/general_aviation.rs` and its submodules.
Each plate is one standard Indicate scene. The export contains the scene
bytes and an index of offsets, physical stack heights, relative sizes and
drive names. Simulate embeds this small export so a clean build can use
its locked Indicate revision without a sibling checkout or a network
request at runtime.

From the Simulate root, regenerate with the matching Indicate sources.

```sh
out="$PWD/adapters/sim-indicate/assets/light-aircraft"
(
    cd ../Indicate
    cargo test --locked -p indicate-instrument-analog
    cargo run --locked -p indicate-instrument-analog --example export_light_aircraft -- "$out"
)
cargo test --locked -p sim-indicate --lib analog
cargo test --locked -p sim-maplibre --lib usd_aircraft
```

The [adapter](../../src/analog.rs) validates scene boundaries and links each
drive to a typed indication. The [USD assembler](../../../sim-maplibre/src/usd_aircraft/dials/layered.rs)
bakes face and disc textures, shares identical discs, and builds relief
from the outlines. Steady flight changes the rigid transforms and compact
readout values. It does not rasterize the faces again.

| Equipment profile | Inputs and reference |
|---|---|
| `pictorial-attitude` | Roll, pitch and validity. [Sigma Tek 5000B family](https://www.sigmatek.com/pages/prod_description/PD_ATT_standard.html). The moving horizon has a separate bank pointer and fixed miniature aircraft. |
| `turn-coordinator` | Body roll and yaw rates, lateral specific force and validity. [Mid-Continent 1394T100 family](https://assets.mcico.com/assets/products/InstallationManuals/1394T100-3B_7B_14RB_im.pdf). The marks represent a two-minute turn. |
| `slaved-hsi` | Magnetic heading, bug, selected course, deviation, glide and flags. [KI 525A in the KCS 55A](https://www.seaerospace.com/product_resources/KCS55A_PG.pdf#page=29). |
| `vor-ils` | OBS, lateral and vertical needles, TO/FROM and independent NAV and glide flags. [KI 209A family](https://www.seam-avionic.com/pdf/chmb45inwx.pdf#page=25). |
| `vor-loc` | OBS, lateral needle, TO/FROM and NAV flag. [KI 208A family](https://www.seam-avionic.com/pdf/chmb45inwx.pdf#page=25). |
| `adf` | Magnetic heading for the card and the bearing of a beacon. [KI 227-01 with the KR 87](https://www.seaerospace.com/documents/kr87pg.pdf). The pointer rests at 90 degrees without a bearing. |
| `marker-lamps` | Outer, middle and inner marker. The colours follow the KMA 26. The layout is an estimate. |

These are original simulator drawings of instrument families. Damping,
colour, relief heights and flag travel are visual estimates. The
[172S configuration](../../../../vehicles/c172s/design/analog_panel.json)
binds each course indicator to `NAV1` or `NAV2`. Rebuild the vehicle
after changing a mounting, profile, receiver or aperture. When adding a
drive, update the Indicate export and the adapter tests together.
