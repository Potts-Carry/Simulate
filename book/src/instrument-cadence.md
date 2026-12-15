# Instrument cadence and latency

Simulate owns scheduling and GPU presentation. Indicate consumes timestamped instrument state and emits drawing commands.
Keep delivery of cockpit instruments independent of the out-the-window (OTW) scenery pass.
A physical cockpit also needs updated needles between scenery frames.

## Engineering targets

Measure these targets on the actual host and display.

| Path | Target |
| --- | --- |
| Cockpit instruments and HUD | At least 60 updates per second during 30 Hz scenery |
| Scenery | 30 Hz floor, 60 Hz when headroom permits |
| C172 flight model | Retain the 250 Hz plant clock |
| Optical camera | Retain 30 Hz timestamped truth exposures |
| Control to visible instrument response | Within 50 ms, preferably 25 ms |
| Control to visible scenery response | Within 80 ms, preferably 50 ms |

The [FAA AC 61-136B](https://www.faa.gov/documentLibrary/media/Advisory_Circular/AC_61-136B.pdf#page=16)
criteria in B.3.3, B.3.4 and C.3 address perceptible delay, stepping and instrument behavior.
They prescribe no common numeric FPS threshold for BATDs or AATDs.
These engineering targets carry no approval or training credit.

Use a hardware stimulus and a photodiode or synchronized high-speed camera to measure input-to-light latency.
Software timestamps cover only part of that path.
Record the display refresh rate, surface size, weather and input device with the results.

## Live display path

- **Input and flight.** Sample pending controller events, integrate keyboard
  and throttle input, then advance the plant. The C172 integrates at 250 Hz.
  The host samples controls on display refreshes. A 250 Hz plant clock by
  itself says nothing about the age of a USB sample. For a dedicated trainer,
  measure hardware reports independently and aim for 250–500 reports per second
  where supported.
- **Instruments.** `CockpitRig` passes the latest display timestamp through
  `sim-indicate` on every refresh. Indicate retains its own instrument
  behavior and validity checks. The PFD, HSI and HUD use the display surface.
  Mechanical pointers, cards, flags, drums and radio readouts get a separate
  GPU draw in the last cockpit pose. An occlusion mask preserves the panel and
  yokes. Only the instrument region is composited and tone mapped. A pilot
  moving a physical control sees the updated 3D yoke on the next world frame.
- **Scenery.** `Presentation` limits the cockpit and forward view to 30 Hz
  under sustained pressure and normally retries full rate after eight seconds. A
  resize, time discontinuity, incompatible viewpoint or missing cached layer
  forces a new render. For a dedicated installation, set
  `SIMULATE_SCENERY_HZ=30` before starting the native application.
  Batch images retain their explicit timing. Handheld browsers use the
  30 Hz scenery budget while refreshing real-time instruments with the browser.
- **Pixel budget.** The 30 Hz mode limits the 3D target to 1,166,400 pixels
  (1440 × 810 at 16:9). This includes the physical cockpit meshes. The high
  quality cloud pass remains 960 × 540 on a 1080p screen. The PFD, HSI and
  HUD stay at display resolution. The optical target retains its calibrated
  size. Set `SIMULATE_SCENERY_MAX_PIXELS=0` for native 3D on desktop or set
  a different pixel count after profiling the hardware. The preexisting
  handheld limit still applies.
- **Optical camera.** The 30 Hz exposure clock remains in simulation time.
  Where the optical slot is enabled, a live split display can defer one
  exposure's GPU work by one refresh to avoid rendering both views together.
  Its original timestamp and truth pose travel together. A flight discontinuity
  discards stale work. The sensor view and offline captures remain immediate.

These paths share the device, GPU queue and window. Stable 60 Hz delivery needs
a display capable of that rate and enough throughput for two instrument draws,
a world frame and the enabled sensor work per 33.33 ms. The scheduler cannot
make up for a throttled browser, GPU saturation or a blocked host event loop.

## Live resolution and pacing

Open **Esc → Flight**. **OTW DRS** and **Perf Overlay** are separate
session settings. Both start off. The Flight tab keeps the last live
measurements while paused.

With offline catalog scenery, enabling dynamic resolution limits the live
cockpit or forward view to the pixel area of 1440 × 810, 1280 × 720 or
1024 × 576. The target keeps its aspect ratio and never grows beyond the
window or device cap. The overlay shows its actual dimensions. Online DEM
flights show **Observe** and a recommendation only. Their ground model
depends on which terrain tiles the ordinary scenery pass keeps resident.
An explicit `SIMULATE_SCENERY_MAX_PIXELS` setting, including zero, takes
precedence. Required optical work, the sensor view, additional cameras,
replay, batch rendering, verification, lunar and space views cannot adapt.

The overlay updates about twice per second. Display Hz and P95 use wall
intervals between interactive redraws that reached presentation. A miss
exceeds the 60 Hz target by more than 1 ms. Scenery Hz counts fresh world
draws and retained percentage counts reuses. Optical preview status refers
to the GPU slot. Exposure timestamps still come from the simulation clock.
These measurements require no GPU readback and exclude scanout latency.

The controller evaluates two-second windows after a half-second settling
period. It omits loading intervals over 80 ms and starts a new measurement
after a resize, interruption or cadence change. Two consecutive windows
with P95 at least 20 ms or at least 15% misses request a lower rung. Three
windows with P95 at most 17.7 ms, at most 2% misses and at least 27 fresh
draws per second request recovery. Each rung lasts at least six measured
seconds. Only a fresh draw can change the target and reset its temporal
history. When the clock has split, it waits for full pixel quality and six
more seconds before retrying full cadence.

## Repeatable profile

Run with a local GPU and the normal C172 assets. Keep other GPU workloads idle.

```sh
SIMULATE_VERIFY_SIZE=1920x1080 SIMULATE_PANEL_FRAMES=600 \
  ./scripts/profile-cockpit.sh cockpit-hd swell,cumulus,eye both
```

The script writes device information, screenshots and CSV files in
`target/panel-cadence/cockpit-hd/{split,coupled}/`. The coupled control requests
new scenery on every refresh in the same executable. The split run requests
30 Hz scenery with 60 Hz inputs. Set `SIMULATE_PANEL_HZ` to 90, 120 or 144
for a higher refresh rate. The profile uses the normal cockpit,
JSBSim, optics, instruments, HUD and final offscreen composite. It verifies
that the plant latches roll and pitch, that Indicate consumes each
display timestamp and heading selection, and that the rendered sensor uses
the correct exposure. The three dial screenshots compare a course and heading
bug change with a retained and a fully redrawn view.

The clock starts after scene warmup. At 144 Hz a display interval can contain
only one completed 250 Hz plant step that began before the current input.
The CSV's `applied_frame` records the last sample applied by the plant.
Control latency uses that sample. At 60, 90 and 120 Hz the test requires the
current roll and pitch on every refresh.

The instrumentation uses a monotonic clock. Each CSV row separates the scheduled
refresh, sampled controls, end of physics, GPU submission and first observed
GPU completion. Inspect the sample interval and queueing delay together.
Completion intervals can vary across a heavy scenery frame and a lighter
panel frame. A 60 Hz FIFO with two refreshes of lead needs each frame ready
within 33.33 ms of its **scheduled** time. Pass `--strict` as the fourth argument to
fail the split profile on any such late frame. Check the first second as well
as the whole run. The GPU callback includes polling uncertainty. The profile
excludes input-device transport, window compositing and physical scanout.

## Measured reference

On 2026-12-13 an Apple M4 running Metal completed the release profile below.
The cockpit composite was 1920 × 1080, the outside view 1440 × 810 and the
optical sensor 800 × 600. Each scene ran for 600 samples at 60 Hz with
a moving C172, heading changes, and synthetic roll and pitch inputs.
All 1,800 samples reached the plant on the current refresh and completed on
the GPU within two scheduled display intervals.

| Scene | Instruments / scenery (Hz) | Sample interval p99 (ms) | GPU completion interval p99 (ms) | Input to GPU p95 / p99 (ms) | Input to next world p95 (ms) |
| --- | --- | --- | --- | --- | --- |
| Swell | 60.00 / 30.00 | 16.93 | 30.24 | 22.44 / 24.41 | 39.22 |
| Cumulus | 59.97 / 29.99 | 16.93 | 27.12 | 22.63 / 23.61 | 39.30 |
| Hurricane eye | 60.00 / 30.00 | 16.93 | 24.66 | 22.78 / 23.46 | 39.36 |

The input-to-physics p95 was 0.17–0.20 ms. This includes the wall time to
execute the scheduled steps. Physical input and scanout still need a bench
measurement. The completion intervals above show why queue depth matters
even when average delivery is 60 Hz.

The 20-second hurricane repeat delivered 1,200 instrument updates and 600
world frames. All 1,200 met the 33.33 ms deadline. Its input-to-GPU p95 was
23.80 ms and the longest observed interval between completions was 29.75 ms.

An earlier cumulus run stalled when old water tiles were evicted. CPU
sampling identified `OsmWaterMask::compute_eroded`. The mask now reads
neighboring tiles once and tests the 5 × 5 neighborhood in packed rows.
At frame 445 the interval from end of physics to submission fell from
69.05 ms to 6.86 ms. This comparison measures a single eviction event.
Tests compare every cell to a scalar reference across tile boundaries.

A separate 300-frame comparison held both the display and 3D view at
1440 × 810. This isolates the change in scheduling from pixel count.

| Scene | Coupled → split instrument rate (Hz) | Coupled → split input to GPU p95 (ms) |
| --- | --- | --- |
| Swell | 58.42 → 60.05 | 41.30 → 22.98 |
| Cumulus | 53.64 → 59.96 | 46.33 → 20.21 |
| Hurricane eye | 48.75 → 59.99 | 52.22 → 20.79 |

Native 1920 × 1080 scenery missed the two-refresh budget in all three
scenes. With the normal split pixel budget and 90 Hz input, the same M4
averaged 89.72–89.78 instrument updates per second, with 112 of 1,620 frames
later than 22.22 ms. Use the 60 Hz target for this machine. Repeat the
profile for each GPU, display mode and aircraft configuration.

```sh
SIMULATE_VERIFY_SIZE=1920x1080 SIMULATE_PANEL_FRAMES=600 \
  ./scripts/profile-cockpit.sh deck-hd swell,cumulus,eye split --strict
SIMULATE_VERIFY_SIZE=1920x1080 SIMULATE_PANEL_FRAMES=1200 \
  ./scripts/profile-cockpit.sh stability eye split --strict
SIMULATE_VERIFY_SIZE=1440x810 SIMULATE_PANEL_FRAMES=300 \
  ./scripts/profile-cockpit.sh matched swell,cumulus,eye both
SIMULATE_VERIFY_SIZE=1920x1080 SIMULATE_PANEL_FRAMES=540 SIMULATE_PANEL_HZ=90 \
  ./scripts/profile-cockpit.sh deck-90 swell,cumulus,eye split
```
