# Next session

## Before connecting

Open **Receivers → Next session** in the staging build. Saved answers work offline.
If recording is off, open **Panel wire log**, enable **Record raw flight capture**
and return through **Next session**. Check the available space. Skip any test that
would interfere with normal operations.

## On the ramp

1. While parked, wait for **Recording on**, **Panel ready** and **Space available**.
   Tap **Read everything** once. It polls the panel and stops if ground permission
   is lost. Equipment, silent channels and unfamiliar data are recorded automatically.
2. If using the HUD altimeter, use **Set baro** to match the panel setting in the
   same units. Compare the readings. If they differ by more than 50 ft, recheck
   both settings and record the difference. A note cannot supply the setting.
3. For each open guided check tap **Start** first. Do the action yourself, enter
   the reading and tap **Finish** while the selection is still active. Wait for
   the answer. Open the settled row only if you want to repeat a check.
4. With a test route, enter the original constraint under **Before**, resend the
   same route yourself and enter the panel reading or `none` under **After**.
   For the separate send check, wait 60 seconds before accepting the route.
   For the restart check begin with a loaded route and wait for reconnection.
   This page never sends a route or changes a setting.
5. Select a VOR or distant fix, turn OBS and enter the dialed course. Station
   variation needs an independent reference.
6. Activate any hold and enter its inbound course, even for right turns or timed
   legs. Then check left turns, distance legs in nautical miles and a set altitude
   in feet separately. Wait for a hold reply each time. Retry a missing reply.
   Unfamiliar fields are saved automatically.

## In flight

Fly normally. No taps, special manoeuvres or notes are needed. Checks resume on the ground.

## Before leaving the aircraft

Reopen **Next session**. Check the latest answers, any recording gaps and the
automatic counts. **Received** means data is available for comparison. A verdict
requires the evidence in the [catalogue](catalog.toml). **Not seen** is fine for
an inventory. Leave unanswered checks for another session.

Use **Share flight** for the private recording and **Share report** for the
assessment. Keep both private. They can reveal routes and the recording can
identify aircraft. [Replay and optional references on the Mac](replay.md).
