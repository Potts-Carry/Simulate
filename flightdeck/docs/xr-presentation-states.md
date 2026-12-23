# FlightDeckXR presentation states

**SIM / NOT FOR FLIGHT.** This records how the `FlightDeckXR` control window, the immersive
flight view, and the outside-world imagery change state, and which guidance each rule follows.
It is an engineering design record, not a compliance finding. The thresholds are engineering
choices for evaluation; no cited document validates these exact values.

The logic lives in `swift/FlightDeckKit/Sources/FlightDeckKit/XrDeckPresentation.swift` (pure,
covered by `XrDeckPresentationTests`). `App/Sources/XrDeckModel.swift` hosts it.

## The cut between cockpit and outside world

| Side | Content | Simulation game | EFVS research |
|---|---|---|---|
| Cockpit | HWD symbology, alerts, SSI, control windows | kept | kept |
| Outside world, base | Real world through passthrough (`See-Through`) | selectable | always |
| Outside world, base | Fully virtual world (`Full VR`) | selectable | removed |
| Outside world, imagery | Synthetic vision (`SVS`) | kept | kept |
| Outside world, imagery | Future display-only simulated scene | may be added here | removed |

`XrDeploymentProfile` is the single switch. Select research with the `--efvs-research` launch
argument or the `FlightDeckXrDeploymentProfile` `Info.plist` key (`efvs-research`).
The render thread reads one `XrOutsideWorldDirective` per frame and needs nothing else to decide
how much imagery to draw, so removing an outside-world layer never touches cockpit symbology.
Sensor imagery for EFVS is not implemented. A database-generated image cannot be used to conduct
an EFVS operation (AC 90-106B A.2.2), so `SVS` stays a supplemental layer (AC 20-185A ¶2.1.2)
and a future sensor layer must remain distinguishable from it (AC 90-106B A.2.3).

A simulated scene such as Google Photorealistic 3D Tiles is display-only. It belongs on the
outside-world side, exists only in the simulation profile, and must follow the one-way boundary
in the repository `AGENTS.md`.

## Stages and pages

One window (`cockpit-deck`) shows every page. Its stage follows what the render loop reports,
not what a button requested.

| Stage | Page | Reached by |
|---|---|---|
| `preflight` | `setup` | Launch; any close of the immersive space; a failed entry |
| `entering` | `setup` (enter disabled) | `Enter Flight XR` |
| `flight` | `flightBar` | Immersive space reported open |
| `flight` | `flightControls` | `Controls`, or an empty-space double-tap |
| `flight` | `flightSettings` | `Settings` (the flight view stays open) |
| `exiting` | unchanged | `Exit`, or closing the control window |

Rules that keep every state complete:

- The render loop reports its own start and exit. A space dismissed by the Digital Crown,
  backgrounding, or an error therefore returns the window to `setup`.
- `Settings` no longer dismisses the flight view, and the double-tap opens controls instead of
  leaving flight.
- Closing the control window ends the flight view, because the window carries the imagery
  control. If the space finishes opening only after that close, it is dismissed again.
- The one-touch imagery clear and the debounced phase reset when the flight view has really
  closed, not when exit is requested, and the phase profile is then derived afresh.
- Account and offline-pack sheets open only from a full panel and close on any stage change.
- The setup panel has a fixed content size, so the content-sized window is deterministic.
- The SSI bar window is not restored and removes itself when no flight view exists. Immersive
  spaces are never restored by visionOS, so a dependent window must not be either.

## Phase of flight

The wire phase (`OwnshipFlightPhase`) is debounced for 2 s. A lost fix holds the last phase,
because an unknown state must not unlock anything.

| Phase | Setup pages | Opaque planning | Traffic filter floor | `SVS` blend over real world |
|---|---|---|---|---|
| No fix | open | open | all | unlimited |
| On ground | open | open | all | limited to grid (16 % blend) |
| Takeoff / climb | locked | locked | relevant | unlimited |
| En route | open | locked | all | unlimited |
| Terminal approach | locked | locked | relevant | unlimited |
| Short final | locked | locked | relevant | limited to grid (16 % blend) |

Locks and the blend limit apply in Live Cockpit, and under any link in the research profile.
A simulator link in the game profile gets the traffic floor only. `Full VR` has no real scene
to protect, so the blend limit never applies to it.

Entering a locked phase closes sheets and collapses `flightSettings` to `flightBar`.
`Settings` stays reachable; the locked sections are disabled in place.
The phase never switches imagery or symbology formats by itself beyond the blend limit, and the
HWD status line annunciates `SVS LIMITED` or `SVS IMAGE OFF` while either applies.

## Guidance behind the rules

| Rule | Source |
|---|---|
| `Clear Image` on the flight bar removes and restores imagery in one action; symbology stays | AC 20-167B ¶4.2.2.1, ¶4.4.1.9; DOT/FAA/AM-26/03; Indicate HWD presentation policy, task rules 6–7 |
| Imagery state is annunciated whether cleared by the pilot or limited by phase | AC 20-167B ¶4.2.2.2 |
| `SVS` limited on the surface and on short final | AC 20-185A ¶4.1.2.4 (no interference with taxi, take-off, approach, landing); AC 20-167B ¶4.1.5.2.2 Note; AM-26/03 (image interfered with flare, landing, rollout) |
| `SVS` terrain is not removed for unusual attitude | AC 20-185A Appendix C ¶C.6 |
| Traffic filter floor and head-down pages cleared in critical phases | AC 25-11B ¶5.10.3, Appendix F ¶F.5.3; DOT/FAA/AM-25/07 (clutter masks unexpected events) |
| Few, non-surprising format changes | AC 25-11B Appendix F ¶F.5.4.2.4 |
| Tracking loss removes conformal layers and is annunciated | AC 20-167B ¶5.1.2, ¶4.4.2.4.10 |
| Dependent windows not restored | Apple, *Adopting best practices for scene restoration* |

Open points for a research build:

- AC 20-167B ¶4.4.1.9 asks for the imagery control at the flight controls. A window button does
  not meet that; a hardware or yoke-mounted input must drive `XrDeckModel.imageryCleared`.
- The FAA has no installation criteria for head-worn displays (AC 20-167B ¶2.1.2 Notes;
  AC 25-11B excludes them). Equivalence to a HUD would have to be shown.
- Apple documents Travel Mode for passengers only. Head tracking in a real cockpit needs a
  separate decision.
- No take-off blend limit is applied, because the phase classifier has no take-off-roll phase.
