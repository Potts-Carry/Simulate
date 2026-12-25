#!/usr/bin/env bash
# Static performance regression guardrails for iPad EFB SwiftUI views (`flightdeck/App/SourcesPad`):
#   1. Forbid direct `ChartSheets` / `SectionalChartpack` disk scan APIs in `SourcesPad/`
#      (all chart-set checks must go through `AeroDataPackStore`'s cached accessors).
#   2. Forbid reading `controller.latestFrame` in the root `PadCockpitView.swift` container
#      so high-frequency `stepPadFrame` updates only invalidate small leaf telemetry views.
#   3. Forbid synchronous `FileManager.contentsOfDirectory(` calls inside SwiftUI view files.
#   7. Require every map to ask `PadMapGpuAccess` before it draws or takes a new canvas size.
#   8. Forbid giving a `PDFView` another document in `updateUIView`.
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

# Rule 4: Forbid occluded material blur inside 94%-opaque cockpitFloatingChrome / cockpitFloatingCapsule.
theme_file="$pad_dir/PadAvionicsTheme.swift"
rule4_hits="$(
    awk '
        /func cockpitFloating(Chrome|Capsule)\(/ { in_fn = 1; start = NR }
        in_fn && /Material/ { printf "%s:%d:%s\n", FILENAME, NR, $0 }
        in_fn && /^    \}$/ { in_fn = 0 }
    ' "$theme_file"
)"
if [[ -n "$rule4_hits" ]]; then
    fail "Occluded Material blur inside opaque cockpitFloatingChrome/cockpitFloatingCapsule:"$'\n'"$rule4_hits"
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

if [[ "$failures" -gt 0 ]]; then
    echo "check-swift-perf-guards: $failures violation(s)" >&2
    exit 1
fi
echo "check-swift-perf-guards: ok"
