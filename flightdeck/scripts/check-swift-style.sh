#!/usr/bin/env bash
# Enforces the rules marked with ● in `flightdeck/App/STYLE.md` on `flightdeck/App/SourcesPad`.
#
# Screens that do not follow the style yet are listed with their number of findings in
# `swift-style-baseline.txt`. A file may not get more findings than listed there, a file with fewer
# must have its entry lowered, and a file that is not listed must have none.
#
# Usage: flightdeck/scripts/check-swift-style.sh [--update] [repo-root]
#   --update lowers entries to the present counts. It never raises one or adds a file.
set -euo pipefail

update=0
if [[ "${1:-}" == "--update" ]]; then
    update=1
    shift
fi
root="${1:-$(cd "$(dirname "$0")/../.." && pwd)}"
pad_dir="$root/flightdeck/App/SourcesPad"
baseline="$root/flightdeck/scripts/swift-style-baseline.txt"

# The design system defines what the views may not.
exempt='^(Design/|PadAvionicsTheme\.swift$)'

rules=(
    'fixed font size|\.system\(size:|systemFont\(ofSize:|SystemFont\(ofSize:'
    'weight above semibold|[wW]eight(\(|: )[^)]*\.(bold|heavy|black)\b|Weight\b.*\.(bold|heavy|black)\b|\.bold\('
    'monospaced text outside .padCode|design: \.monospaced|\.monospaced\(\)'
    'colour literal|Color\((\.sRGB|red:|hue:|white:)|UIColor\((red:|white:|hue:)|Color\.(orange|yellow|cyan|mint|teal|indigo|purple|pink|brown)\b'
    'outline|\.strokeBorder\('
    'capsule|Capsule\(\)'
    'dialog that points at a section|\.confirmationDialog\('
    'row dimmed because it opens nothing|\.disabled\((on[A-Z][A-Za-z]*|[A-Za-z]+\.text) == nil\)'
    'device named in text instead of PadDevice.name|"[^"]*[^A-Za-z](iPad|iPhone)[^A-Za-z]|"(iPad|iPhone)[^A-Za-z]'
    'swipe button in the accent colour, use .padSwipeToRemove|\.swipeActions\('
    'symbol beside text of any size, use PadSymbolLabel|\.frame\(width: (Self|[A-Z][A-Za-z]*)\.symbolWidth\)'
    'close button of its own, use PadCloseButton or PadCloseItem|Button\("(Done|Close)"(, action|\) \{ dismiss)'
    'corner radius of its own, use PadStyle|[cC]ornerRadius: ([5-9]|[1-9][0-9])|\.(presentationC|c)ornerRadius\('
    'internal issue number in text|"[^"]*\([A-Z]-[0-9]{2}[^"]*"'
)

findings_in() {
    local file="$1" rule
    for rule in "${rules[@]}"; do
        { grep -nE "${rule#*|}" "$file" || true; } \
            | { grep -vE '^[0-9]+:[[:space:]]*//' || true; } \
            | sed "s#^#  ${rule%%|*}: line #"
    done
}

allowed_for() {
    awk -v file="$1" '$2 == file { print $1 }' "$baseline"
}

# The files that a rule matches or the baseline lists; the others have nothing to report.
# One grep reads them all. Starting one for each rule and file takes many minutes on Windows.
files_to_check() {
    local rule patterns=()
    for rule in "${rules[@]}"; do
        patterns+=(-e "${rule#*|}")
    done
    {
        grep -rlE "${patterns[@]}" "$pad_dir" --include='*.swift' || true
        awk -v dir="$pad_dir" 'NF { print dir "/" $2 }' "$baseline"
    } | LC_ALL=C sort -u
}

failures=0
new_baseline="$(mktemp)"
trap 'rm -f "$new_baseline"' EXIT

while IFS= read -r path; do
    name="${path#"$pad_dir"/}"
    [[ "$name" =~ $exempt || ! -f "$path" ]] && continue
    found="$(findings_in "$path")"
    count=0
    [[ -n "$found" ]] && count="$(wc -l <<<"$found" | tr -d ' ')"
    allowed="$(allowed_for "$name")"
    allowed="${allowed:-0}"
    if ((count > allowed)); then
        echo "check-swift-style: $name has $count findings, $allowed allowed:"$'\n'"$found" >&2
        failures=$((failures + 1))
        ((allowed > 0)) && echo "$allowed $name" >>"$new_baseline"
    elif ((count > 0)); then
        echo "$count $name" >>"$new_baseline"
    fi
    if ((count < allowed && update == 0)); then
        echo "check-swift-style: $name improved from $allowed to $count findings; run with --update" >&2
        failures=$((failures + 1))
    fi
done < <(files_to_check)

if ((update == 1)); then
    cp "$new_baseline" "$baseline"
else
    while read -r _ name; do
        if [[ -n "$name" && ! -f "$pad_dir/$name" ]]; then
            echo "check-swift-style: $name is in the baseline but does not exist; run with --update" >&2
            failures=$((failures + 1))
        fi
    done <"$baseline"
fi

# Text also comes from the kit, and iOS shows the permission texts of the project file.
brands="$({
    grep -rnE '"[^"\\]*\b(Garmin|GARMIN|Connext)\b' \
        "$root/flightdeck/App" "$root/flightdeck/swift/FlightDeckKit/Sources" \
        --include='*.swift' --include='project.yml' || true
} | { grep -vE '^[^:]+:[0-9]+:[[:space:]]*//' || true; })"
if [[ -n "$brands" ]]; then
    echo "check-swift-style: text names the maker of a panel:"$'\n'"${brands//"$root/"/  }" >&2
    failures=$((failures + 1))
fi

# The heads of a table share one line height, and a narrow column breaks them inside a word.
heads="$(grep -rlE 'static func header\(' "$pad_dir" --include='*.swift' | LC_ALL=C sort | xargs awk '
    FNR == 1 { inside = 0 }
    /static func header\(/ { inside = 1; kept = 0; line = FNR; indent = match($0, /[^ ]/) }
    inside && /\.lineLimit\(1\)/ { kept = 1 }
    inside && /^ *}$/ && match($0, /}/) == indent {
        if (!kept) { print FILENAME ":" line }
        inside = 0
    }
')"
if [[ -n "$heads" ]]; then
    echo "check-swift-style: column heads can break inside a word:"$'\n'"${heads//"$root/"/  }" >&2
    failures=$((failures + 1))
fi

# On a small screen iOS lets the bar of a page scroll away, and Cancel and Save with it.
forms="$(grep -rlE 'placement: \.confirmationAction' "$pad_dir" --include='*.swift' \
    | xargs grep -lE 'Button\("Cancel"\)' | xargs grep -LE '\.padFormBar\(\)' || true)"
if [[ -n "$forms" ]]; then
    echo "check-swift-style: Cancel and Save can scroll away, add .padFormBar():"$'\n'"${forms//"$root/"/  }" >&2
    failures=$((failures + 1))
fi

# Two places for sheets drift apart, and the map makes room for one only.
places="$(grep -rnE '\.presentation(BackgroundInteraction|Placement)\(' "$pad_dir" --include='*.swift' \
    --exclude='PadMapSheetPlace.swift' || true)"
if [[ -n "$places" ]]; then
    echo "check-swift-style: place of a sheet on the map, use .padMapSheetPlace:"$'\n'"${places//"$root/"/  }" >&2
    failures=$((failures + 1))
fi

# The system draws grey text in a sheet that is not full height so faint that it is hard to read. The sheet turns
# that off, and a page in a NavigationStack has to do so again.
heights="$(grep -rnE '(^|[^a-zA-Z])presentationDetents\(' "$pad_dir" --include='*.swift' \
    --exclude='View+PadSheet.swift' || true)"
pages="$(grep -rlE 'NavigationStack( |\()' "$pad_dir" --include='*.swift' --exclude='View+PadSheet.swift' \
    | xargs grep -LE 'PadPage|\.padList\(|\.padReadableGrey\(' || true)"
if [[ -n "$heights$pages" ]]; then
    echo "check-swift-style: faint grey text, use .padSheetHeights and .padReadableGrey:"$'\n'"${heights//"$root/"/  }${pages//"$root/"/  }" >&2
    failures=$((failures + 1))
fi

# A path in someone's home folder works on one computer only.
homes="$(grep -rnE '"/(Users|home)/' "$root/flightdeck" \
    --include='*.swift' --include='*.rs' --include='*.py' \
    --exclude-dir=.build --exclude-dir=target || true)"
if [[ -n "$homes" ]]; then
    echo "check-swift-style: path in a home folder:"$'\n'"${homes//"$root/"/  }" >&2
    failures=$((failures + 1))
fi

if ((failures > 0)); then
    echo "check-swift-style: $failures failure(s); see flightdeck/App/STYLE.md" >&2
    exit 1
fi
echo "check-swift-style: OK"
