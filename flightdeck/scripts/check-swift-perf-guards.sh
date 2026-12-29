#!/usr/bin/env bash
# Static performance regression guardrails for iPad EFB SwiftUI views (`flightdeck/App/SourcesPad`):
#   1. Forbid direct `ChartSheets` / `SectionalChartpack` disk scan APIs in `SourcesPad/`
#      (all chart-set checks must go through `AeroDataPackStore`'s cached accessors).
#   2. Forbid reading `controller.latestFrame` in the root `PadCockpitView.swift` container
#      so high-frequency `stepPadFrame` updates only invalidate small leaf telemetry views.
#   3. Forbid synchronous `FileManager.contentsOfDirectory(` calls inside SwiftUI view files.
#   7. Require every map to ask `PadMapGpuAccess` before it draws or takes a new canvas size.
#   8. Forbid giving a `PDFView` another document in `updateUIView`.
#   9. Keep the map buttons on glass that suits the map under it, flows together and swells.
#  10. Forbid opening a point or an airspace past `inspect(_:)`, which knows whether the plan is open.
#  11. Move the map through `PadMapCamera.move` alone, and show a route flat and north up.
#  12. Let the map go on when the fingers leave it after a pinch or a turn.
#  14. Keep the published lists off the main thread, and the progress of a download in its own row.
#
# Usage: flightdeck/scripts/check-swift-perf-guards.sh [repo-root]
set -euo pipefail

root="${1:-$(cd "$(dirname "$0")/../.." && pwd)}"
pad_dir="$root/flightdeck/App/SourcesPad"

failures=0
fail() {
    echo "check-swift-perf-guards: $*" >&2
    failures=$((failures + 1))
}

strip_line_comments() {
    grep -vE '^[0-9]+:[[:space:]]*//' || true
}

# Rule 1: No direct ChartSheets / SectionalChartpack disk scan APIs in SourcesPad.
rule1_hits="$(
    { grep -rnE '(ChartSheets|SectionalChartpack)\.(installedPaths|installedEntries|installedSheetIds|installSummary|isInstalled|sourceHost)\(' \
        "$pad_dir" --include='*.swift' || true; } | strip_line_comments
)"
if [[ -n "$rule1_hits" ]]; then
    fail "Direct ChartSheets disk scan call in SourcesPad (use AeroDataPackStore cached methods instead):"$'\n'"$rule1_hits"
fi

# Rule 2: No `controller.latestFrame` reads in root PadCockpitView.swift.
cockpit_view="$pad_dir/PadCockpitView.swift"
rule2_hits="$(
    { grep -rnE 'controller\.latestFrame' "$cockpit_view" || true; } | strip_line_comments
)"
if [[ -n "$rule2_hits" ]]; then
    fail "Root PadCockpitView.swift must not subscribe to high-frequency controller.latestFrame:"$'\n'"$rule2_hits"
fi

# Rule 3: No synchronous contentsOfDirectory scans inside SwiftUI view/panel/bar/control files.
rule3_files=()
while IFS= read -r f; do
    rule3_files+=("$f")
done < <(grep -rlE --include='*.swift' ':[[:space:]]*(View|ViewModifier)[[:space:]]*\{' "$pad_dir" | sort)

if [[ ${#rule3_files[@]} -gt 0 ]]; then
    rule3_hits="$(
        { grep -rnE 'contentsOfDirectory\(' "${rule3_files[@]}" || true; } | strip_line_comments
    )"
    if [[ -n "$rule3_hits" ]]; then
        fail "Synchronous FileManager.contentsOfDirectory in SwiftUI view file:"$'\n'"$rule3_hits"
    fi
fi

# Rule 4: there is one kind of glass, `padGlass`. Kinds with a tint, an outline or a shadow of their own look
# black over one map and grey over the next.
rule4_hits="$(
    { grep -rnE '\.glassEffect\(|buttonStyle\(\.glass|GlassButtonStyle|Glass\.(regular|clear)' "$pad_dir" --include='*.swift' || true; } \
        | strip_line_comments | grep -v 'Map/PadMapGlass\.swift:' || true
)"
if [[ -n "$rule4_hits" ]]; then
    fail "Glass of its own kind (use padGlass):"$'\n'"$rule4_hits"
fi

# Rule 5: MaplibreMetalView.swift may read parent.controller.isEarthNavdataUsable only inside currentResolvedPacks().
maplibre_view="$pad_dir/MaplibreMetalView.swift"
rule5_count="$(
    { grep -rnE 'parent\.controller\.isEarthNavdataUsable' "$maplibre_view" || true; } | strip_line_comments | wc -l | tr -d ' '
)"
if [[ "$rule5_count" -gt 1 ]]; then
    rule5_hits="$({ grep -rnE 'parent\.controller\.isEarthNavdataUsable' "$maplibre_view" || true; } | strip_line_comments)"
    fail "Uncached parent.controller.isEarthNavdataUsable in MaplibreMetalView.swift (expected <= 1 site, inside currentResolvedPacks):"$'\n'"$rule5_hits"
fi

# Rule 6: the record of applied layer visibility is filled in only where a style is built.
# Filled in for a running map it claims changes nobody made, and switching a layer on does nothing.
rule6_hits="$(grep -nE 'lastAppliedLayerVisibility = ' "$pad_dir/MaplibreMetalView.swift" || true)"
if [[ "$(grep -c . <<<"$rule6_hits")" -ne 1 ]]; then
    fail "lastAppliedLayerVisibility must be assigned at exactly one site, after the map is created:"$'\n'"$rule6_hits"
fi

# Rule 7: a map asks PadMapGpuAccess before it draws or takes a new canvas size.
# iPadOS drops GPU work from a background app without an error, and the renderer then keeps using
# what it believes it sent: a size lost that way leaves the route line floating off the globe.
rule7_hits="$(
    find "$pad_dir" -type f -name '*.swift' -print0 | sort -z | xargs -0 awk '
        FNR == 1 { in_fn = 0 }
        /func (draw\(in view: MTKView\)|handleCanvasResize\()/ {
            in_fn = 1; asked = 0; name = $0; line = FNR
            indent = match($0, /[^ ]/) - 1
        }
        in_fn && /guard PadMapGpuAccess\.isAllowed else \{ return \}/ { asked = 1 }
        in_fn && /^ *}$/ && match($0, /}/) - 1 == indent {
            if (!asked) { printf "%s:%d:%s\n", FILENAME, line, name }
            in_fn = 0
        }
    '
)"
if [[ -n "$rule7_hits" ]]; then
    fail "Map drawing that does not ask PadMapGpuAccess.isAllowed first:"$'\n'"$rule7_hits"
fi

# Rule 8: a PDFView keeps the document it was made with; another document takes another view.
# Changing it gives up the focus of the old page, and SwiftUI then reads itself while it updates,
# which never ends: the app freezes when another plate is chosen.
rule8_hits="$(
    find "$pad_dir" -type f -name '*.swift' -print0 | sort -z | xargs -0 awk '
        FNR == 1 { in_fn = 0 }
        /func updateUIView\(/ { in_fn = 1; indent = match($0, /[^ ]/) - 1 }
        in_fn && /\.document = / { printf "%s:%d:%s\n", FILENAME, FNR, $0 }
        in_fn && /^ *}$/ && match($0, /}/) - 1 == indent { in_fn = 0 }
    '
)"
if [[ -n "$rule8_hits" ]]; then
    fail "PDFView given another document in updateUIView (use .id(_:) to make a new view):"$'\n'"$rule8_hits"
fi

# Rule 9: the map buttons are one body of glass, as in Apple Maps. A button comes and goes with
# `camera.buttons` and flows out of and into the glass above it, which swells meanwhile. All controls over
# the map have the same glass, and are light or dark together: light glass on a dark map is a flat grey
# plate, and signs that turn black over a bright spot of a satellite picture turn white again beside it.
buttons_view="$pad_dir/Map/PadMapButtons.swift"
map_glass="$pad_dir/Map/PadMapGlass.swift"
require() {
    grep -qF -- "$2" "$1" || fail "${1#"$root"/} lacks \`$2\`: $3"
}
require "$buttons_view" 'PadGlassContainer(' "buttons outside one container do not flow together"
require "$buttons_view" '.animation(.smooth(duration: 0.4), value: camera.buttons)' "buttons come and go in one jump"
require "$map_glass" 'colorScheme, camera.controlsTone == .light ? .light : .dark' "the glass has to follow the drawn map"
require "$map_glass" 'isPadGlassShaded, camera.controlsTone == .shaded' "white text cannot be read over sand, ice or paper"
require "$pad_dir/Map/PadMapCamera.swift" 'ground.tone(brightness:' "Rust decides the tone of the controls, by the kind of map first"
# The row with the search, the map buttons, the briefing item and the dock.
if [[ "$(grep -cF '.padMapTone(mapCamera)' "$cockpit_view")" -lt 4 ]]; then
    fail "PadCockpitView.swift: a group of controls lacks .padMapTone(mapCamera), so it stays dark over a bright chart"
fi
scheme_hits="$({ grep -rnE '\.preferredColorScheme\(' "$pad_dir" --include='*.swift' || true; } | strip_line_comments)"
if [[ -n "$scheme_hits" ]]; then
    fail "preferredColorScheme fixes the colour of the clock and the signal, which the system fits to the map:"$'\n'"$scheme_hits"
fi
require "$pad_dir/FlightDeckPadApp.swift" '.padDarkWindow()' "the keyboard, alerts and menus are white at night in a device that is set to light"
require "$map_glass" '.glassEffectTransition(.matchedGeometry)' "buttons fade in and out in place"
require "$map_glass" 'PadGlassSwell(part: .label, trigger: neighbour)' "the label has to dissolve while the glass swells"
require "$map_glass" 'PadGlassSwell(part: .glass, trigger: neighbour)' "the glass has to swell"
rule9_hits="$(
    # Every glass but the lowest one, the compass, has a neighbour below that comes and goes.
    { grep -nE 'padMapGlass\(' "$buttons_view" || true; } | grep -vE 'neighbour: |compass\.padMapGlass' || true
)"
if [[ -n "$rule9_hits" ]]; then
    fail "Map button that does not swell when the button below it comes or goes:"$'\n'"$rule9_hits"
fi

# Rule 10: what is tapped on the map opens through `inspect(_:)`. iPadOS holds a second sheet back
# while the plan is open, and it would jump up unasked when the plan is closed.
rule10_hits="$(
    awk '
        /func inspect\(_ subject: PadPlanInspection\)/ { in_fn = 1; indent = match($0, /[^ ]/) - 1 }
        # Fresh data for a sheet that is open already is fine.
        !in_fn && /inspected(Waypoint|Airspace) = / && !/= (nil|fresh)/ { printf "%s:%d:%s\n", FILENAME, FNR, $0 }
        in_fn && /^ *}$/ && match($0, /}/) - 1 == indent { in_fn = 0 }
    ' "$cockpit_view"
)"
if [[ -n "$rule10_hits" ]]; then
    fail "Point or airspace opened past inspect(_:):"$'\n'"$rule10_hits"
fi

# Rule 11: the map moves through `mapCamera.move`, which knows the way and the pace. Another value in
# `orbit` is a jump: only for another planet, and before the map has been drawn.
rule11_hits="$(
    awk '
        /private func startOnRoute\(\)/ { in_fn = 1; indent = match($0, /[^ ]/) - 1 }
        !in_fn && /^ *orbit(\.[a-zA-Z]+)? = / && !/= \.[a-zA-Z]*Default$/ { printf "%s:%d:%s\n", FILENAME, FNR, $0 }
        in_fn && /^ *}$/ && match($0, /}/) - 1 == indent { in_fn = 0 }
    ' "$cockpit_view"
)"
if [[ -n "$rule11_hits" ]]; then
    fail "The map jumps instead of moving through mapCamera.move:"$'\n'"$rule11_hits"
fi
require "$cockpit_view" 'zoom: view.zoom, bearingDeg: 0' "a route is read flat and north up, however the map lay before"
require "$cockpit_view" '.task(id: sheetOverMap) { await keepInSight() }' "the keyboard under the plan covers the route that is being edited"
require "$pad_dir/Map/PadMapSheetPlace.swift" 'keyboardDidHideNotification' "a plan sheet that may be full height before the keyboard has gone covers the map"
require "$pad_dir/Map/PadMapSheetPlace.swift" 'presentationPlacement(isBesideMap ? .leading : .automatic)' "in a low window the plan and the keyboard cover the whole map"
require "$cockpit_view" 'takeRouteEditPlaces(under: mapCover' "an edit made while the map is covered is never shown on it"
require "$pad_dir/PadBarPlaces.swift" 'layoutGuide(for: .bar(onEdge:' "the buttons beside the map lie under the clock and the signal at the side"
require "$pad_dir/Map/PadMapSheetPlace.swift" 'MapCardHeight.leavesMap(' "in a low window the plan is a strip between the keyboard and a map that shows nothing"
require "$pad_dir/PadLayoutMetrics.swift" 'MapControlMargin.insideSafeArea(' "the margin is added to the safe area"
if [[ "$(grep -cE 'margin\(inside: safeAreaInsets\.' "$pad_dir/PadLayoutMetrics.swift")" -ne 4 ]]; then
    fail "PadLayoutMetrics.swift: the margin at each of the four edges comes from MapControlMargin, so that it is never added to the safe area"
fi
require "$cockpit_view" 'onBarPlacesChange' "the buttons beside the map cover the altitude of the head-up display"

# Rule 12: the map does not stop dead when the fingers leave it. A pinch and a turn end one after the
# other, and whichever is last hands both speeds to the renderer.
require "$maplibre_view" 'startCoast(from: gr, in: view)' "a released pan must go on"
require "$maplibre_view" 'if isPinchingGesture, !isRotatingGesture { startSpin(from: gr, in: view) }' "a released pinch must go on"
require "$maplibre_view" 'if isRotatingGesture, !isPinchingGesture { startSpin(from: gr, in: view) }' "a released turn must go on"
require "$maplibre_view" 'zoom_velocity: pinchSpeed.zoomVelocity(at: now)' "the zoom must go on as fast as the fingers zoomed"
require "$maplibre_view" 'pinchSpeed.bearingVelocity(at: now)' "the turn must go on as fast as the fingers turned"
require "$pad_dir/Map/PadMapCameraMotion.swift" 'maplibre_visionos_decelerate_pinch(' "the renderer slows a pinch down, as it does a pan"

# Rule 13: a field for codes shows what goes into the flight plan while it is typed. A plain TextField
# goes on showing the typed text, and an answer to older text must not remove a newer letter.
require "$pad_dir/File/PadFilingTextRow.swift" 'PadCorrectedTextField(name' "a character that no flight plan can carry stays on the screen"
require "$pad_dir/Aircraft/PadAircraftRescueSection.swift" 'isCorrectedWhileTyping: true' "a character that no flight plan can carry stays on the screen"
require "$pad_dir/Design/PadCorrectedTextField.swift" 'if typed == drawn { typed = answer }' "a fast typist loses letters"

# Rule 14: Downloads. The published lists have hundreds of entries, so they are read, merged and sorted
# in the background. Every step of a download changes its phase, so only the row that shows it reads it.
kit_dir="$root/flightdeck/swift/FlightDeckKit/Sources/FlightDeckKit"
rule14_hits="$(
    { grep -rnE '(parseRemoteManifestEntries|ChartSheets\.(sheets|upcomingSheets))\(' "$kit_dir" "$pad_dir" \
        --include='*.swift' || true; } \
        | { grep -vE '/(AeroCatalog|AeroDataPackStore\+Ipns)\.swift:|static func parseRemoteManifestEntries\(' || true; }
)"
if [[ -n "$rule14_hits" ]]; then
    fail "A published list is read outside AeroCatalog, where it can block the main thread:"$'\n'"$rule14_hits"
fi
require "$kit_dir/AeroDataPackStore+Ipns.swift" '@concurrent nonisolated func fetchIpnsProductManifests(' "the lists of the products are read on the main thread"
rule14_phase_hits="$({ grep -nE 'phase\(of:' "$pad_dir/Downloads/PadChartSetMember.swift" || true; } | strip_line_comments)"
if [[ -n "$rule14_phase_hits" ]]; then
    fail "The list of members must not read the progress of one:"$'\n'"$rule14_phase_hits"
fi
require "$pad_dir/Downloads/Coverage/MaplibreCoverageMetalView+Coordinator.swift" 'shownItems != parent.items' "the coverage map writes out all areas on every frame"

# Rule 15: a page behind `navigationDestination(isPresented:)` is at random rebuilt thousands of times
# when it is the first one opened after a start, and the main thread stands still for seconds. Two of
# them on one view did so nearly every time. A destination with an item does not.
rule15_hits="$({ grep -rnE 'navigationDestination\(isPresented:' "$pad_dir" --include='*.swift' || true; })"
if [[ -n "$rule15_hits" ]]; then
    fail "A page opens with a flag, which can freeze the app. Use navigationDestination(item:):"$'\n'"$rule15_hits"
fi

# Rule 16: a passkey may be on a security key. The sheet offers one only if its request goes along, and
# no simulator has a key that would show what is missing.
passkey_authenticator="$pad_dir/PadPasskeyAuthenticator.swift"
passkey_requests="$pad_dir/PadPasskeyRequests.swift"
require "$passkey_authenticator" 'PadPasskeyRequests.securityKey(options, challenge: challengeData),' "nobody can sign in with a security key"
require "$passkey_authenticator" 'PadPasskeyRequests.newSecurityKey(options, challenge: challengeData, userID: userIdData),' "no passkey can be saved on a security key"
require "$passkey_authenticator" 'case .immediatelyAvailable: [PadPasskeyRequests.passkey(options, challenge: challengeData)]' "the sign-in at the start asks for a security key before the pilot has asked for anything"
require "$passkey_requests" 'request.residentKeyPreference = .required' "a security key that does not keep the account cannot open it, because the app asks for no user name"
require "$passkey_requests" 'request.excludedCredentials = ids(of: options.excludeCredentials).map(securityKeyDescriptor)' "a second passkey on the same security key replaces the first"

# Rule 17: a map that is built anew mostly gets the address of the one before. Taken for that one, it is
# not told what lies over it, and draws the chart beside its own labels.
require "$maplibre_view" 'lastRenderedMapPtr = nil' "a new map passes for the one drawn last when it gets the same address"

# Rule 18: in a narrow window, as on a folded phone, the panels of the map are sheets. Two sheets asked for
# at once push each other away without end, so everything opens over the one in front, and a panel closes for a page.
require "$cockpit_view" 'isAsked.wrappedValue && sheetHost == host' "folding the phone with a panel beside the plan never comes to rest"
for host in 'base, on: .map' 'plan, on: .plan'; do
    require "$cockpit_view" "withSheets($host)" "what is asked for here comes up only when another sheet is closed"
done
require "$cockpit_view" 'on: .card' "what is asked for beside a card comes up only when the card is closed"
require "$cockpit_view" 'if context.isCompact, isPageOpen {' "folding the phone with a panel beside another sheet never comes to rest"

# Rule 19: a phone that is folded lays its window out in steps, and leaves what a full sheet covers as it was.
require "$cockpit_view" 'if sheetOverMap.isOfOtherWindow(than: restingMap) {' "folding the phone with the plan open shows the whole globe instead of the route"
require "$pad_dir/Map/PadMapSheetPlace.swift" '.onWindowSizeChange { place.window = $0 }' "folding the phone leaves the plan as high as the window, with no map above it"

# Rule 20: the bar over the map has a fixed height, by which everything below is placed. Text of an
# accessibility size grows out of it and runs under the clock of the phone.
require "$pad_dir/PadViewControls.swift" '.padMapBarButton()' "large text pushes the switch between map and 3D view under the clock"
require "$pad_dir/Search/PadMapSearchBar.swift" '.padMapBarText()' "large text turns the search bar into a tall block"

# Rule 21: the card of a place covers a part of the map, and the place may be under it. The mark of the place is
# a layer of the map, because a view over the map would run behind it. It is the last layer: the last one is placed
# first, and the names and symbols around make room for it.
require "$cockpit_view" '.task(id: PadSubjectOnMap(' "the card of a place stands on the place"
require "$cockpit_view" 'selectedPlace: visit?.selectedPlace,' "nothing on the map says which place the open card is about"
if [[ "$(grep -c 'syncSelectedPlaceIfNeeded(mapPtr: existing)' "$pad_dir/MaplibreMetalView.swift")" -ne 2 ]]; then
    fail "MaplibreMetalView.swift has to move the mark of the selected place wherever it brings the sources of the map up to date"
fi
if ! awk '
    /append\(contentsOf: / { is_last = /FlightDeckAeroStyleLayers\.selectedPlace\(/; if (is_last) marks++ }
    /^        return out$|^        let root: \[String: Any\] = \[$/ { if (is_last) ends++; is_last = 0 }
    END { exit !(marks == 2 && ends == 2) }
' "$pad_dir/EarthStyleBuilder.swift"; then
    fail "EarthStyleBuilder.swift has to add the mark of the selected place as the last layer of both maps, or names cover it"
fi

# Rule 22: a row that comes and goes with the position of the aircraft moves the buttons below it under the finger.
require "$pad_dir/Point/PadPointFacts.swift" 'value: way.map { PadPointWords.distance($0.distanceNm) }' "losing the position moves what is below the distance"
require "$pad_dir/Map/PadNearbyPoints.swift" 'Distance not known without a position' "losing the position moves what is below the distance"

# Rule 23: a point that is held is dragged alone. A gesture that goes on beside it, or takes over when the page is
# stopped, slides the sheet away under the finger, and the point never gets another place.
if grep -qE 'shouldRecognizeSimultaneouslyWith|isScrollEnabled = false' "$pad_dir/Plan/PadRouteChipDrag.swift"; then
    fail "PadRouteChipDrag.swift has to leave the page and the sheet out of the drag, not run beside them or stop the page"
fi
require "$pad_dir/Plan/PadRouteChipDrag.swift" 'scroll: PadRouteDragScroll(' "a point cannot be dragged to a part of a long route that is out of sight"
require "$pad_dir/Plan/PadRouteInputContainer.swift" 'rows.isScrollEnabled ? 0.25 : 0.16' "a point that is moved soon after it is touched slides the sheet instead"
require "$pad_dir/Plan/PadRouteInputField.swift" 'page: pageHeight' "a long route pushes what is found for the typed words under the keyboard"

# Rule 24: charts come one by one while the pilot looks at the map. A map that is made anew for each of them goes
# blank and draws everything again, a hundred times for all charts of the country.
if [[ "$(grep -c 'bringSheets(desiredSheets, onto: existing' "$pad_dir/MaplibreMetalView.swift")" -ne 2 ]]; then
    fail "MaplibreMetalView.swift has to put new charts on the map that stands, wherever it decides whether to make another"
fi
if grep -nE '(sectionalSheetRevision|chartSetRevisions|[dD]raped?SectionalManifestUrl).* == ' "$pad_dir/MaplibreMetalView.swift"; then
    fail "MaplibreMetalView.swift makes the map anew for a new chart; ask MapSheets.change(to:) what the map needs"
fi

if [[ "$failures" -gt 0 ]]; then
    echo "check-swift-perf-guards: $failures violation(s)" >&2
    exit 1
fi
echo "check-swift-perf-guards: ok"
