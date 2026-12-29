# FlightDeck Pad style

Rules for screens in `SourcesPad`. The tokens and components are in `SourcesPad/Design/PadDesignSystem.swift`; `flightdeck/scripts/check-swift-style.sh` enforces the rules marked with ●.

## Order of a screen

1. What the pilot has to decide now.
2. The values that decide it, with their source and age.
3. Everything else, one tap away.

Show a problem beside the thing that causes it. A screen may also count its problems, and that count leads to the first one.

## Text

- ● Use the text roles (`.padTitle`, `.padSection`, `.padBody`, `.padValue`, `.padDetail`, `.padNote`). No fixed sizes: text follows the reader's text size setting.
- ● Weights up to semibold. Size and position give rank, not heavier weights.
- ● Say "panel" and "receiver", not who makes them: the app connects to several. The name a connected device reports may be shown.
- ● The app runs on iPhone too. Text names the device it runs on with `PadDevice.name`.
- ● `.padCode` is only for text whose characters have meaning by position: METARs, ICAO messages, coordinates. Numbers use tabular digits of the normal face.
- Sentence case. Capitals only for identifiers and names that are always written so (KEWR, METAR, VFR).
- Write what a pilot would say. No internal names, issue numbers or codes in anything a pilot can read.
- Give units with every number and `Z` with every UTC time.

## Colour

- ● Colours come from `PadTheme` and the design system. No literals in views.
- `PadTheme.accent` means "you can tap this". Nothing else uses it, except the flight category MVFR.
- Red, amber and green mean stop, caution and good, through `PadStatus`, always with a symbol and words.
- Magenta is the active leg; cyan is a target chosen for guidance. They are not used in planning screens for anything else.
- Everything else is primary, secondary or tertiary text on the card colour.

## Layout

- Group rows in `PadSection`. A card contains rows and hairlines, never another card.
- ● No outlines. Surfaces differ by fill.
- ● No capsules around text that cannot be tapped. A state is a symbol and a word.
- Spacing comes from `PadStyle.Space`. Rows and buttons are at least 44 points high.
- Values that are compared stand in columns, right-aligned.
- ● Column heads (`static func header`) stay on one line. Where the columns do not fit, the values go below the name.
- ● A page with Cancel and Save keeps them in sight with `padFormBar()`.
- ● Glass belongs to controls that float over the map, not to content in sheets. There is one kind, `padGlass`. No control has a tint, an outline or a shadow of its own.
- ● All controls over the map are light or dark together (`padMapTone`). Rust decides which (`map_ground`): they are light over a bright chart or bright relief, and dark over everything else, also over ice and sand in pictures from above. Dark ones are shaded over every map that has bright places, so that small white text is read there. Cards, panels, notices and pages are always dark.
- Text and symbols on glass use `.primary`, `.secondary` and the colours of `PadTheme`, which have a darker form for light glass.
- The button that opens the layers shows which kind of map there is.
- ● The system colours the clock and the signal. The app never asks for a colour scheme with `preferredColorScheme`, which would fix them; `padDarkWindow` keeps the app dark.
- What a control does next is decided in Rust, so that it works alike on every system. How it looks is up to each app.

## Edges and corners

These follow Apple's design guidance ("Get to know the new design system", WWDC25) and Apple Maps.

- ● Controls that float over the map stand 16 points from the edges of the window, or where the system puts a bar at that edge if that is further in: 24 points at all four edges of an iPhone Duo. The larger of both counts, never their sum. `PadLayoutContext` declares this once, with `MapControlMargin`, and every control, panel and notice uses it.
- Buttons at the side begin one margin below the clock and the signal that the system shows there.
- Things that float side by side or below each other are 8 points apart (`PadMetrics.controlSpacing`).
- A sheet keeps the distance, the corners and the grabber that the system gives it.
- There are three kinds of corners. A control is a capsule or a circle: the radius is half of its height. Surfaces that lie in each other run parallel: the inner radius is the outer one less the gap. Everything else has a fixed radius.
- ● Every radius is in `PadStyle`, where the outer ones are worked out from the inner ones. No numbers in views, no `presentationCornerRadius`. Drawn marks up to 4 points are free.
- Rounded rectangles are `.continuous`, as the corners of the screen are.
- A card in a page that scrolls has a fixed radius. A radius that follows the corner of the screen would change while the card moves past it.

## Sheets and cards

- What the pilot looks at on the map (a point, an airspace, a touched spot, a leg that is being set up) and the briefing open in one card. It stands where the plan stands, at the left of the map or below it, and a second one takes the place of the first.
- ● Every sheet gets its heights from `.padSheetHeights`, and a page in a `NavigationStack` that is neither a `PadPage` nor a `.padList` has `.padReadableGrey`. Without them the system draws grey text in a sheet that is not full height at a contrast of 3:1.
- ● `.padMapSheetPlace` alone decides where a sheet on the map stands. The map goes on being usable beside it.
- With a keyboard on the screen a sheet stands on the keyboard only if a leg can be seen above it (`MapCardHeight.leavesMap`). In a lower window it takes the full height.
- The map marks the place that a card is about with its own symbol, larger, on a light grey ground with a black outline and a thin light edge, and with its name. White would dazzle at night. A spot without a symbol gets a black dot. The mark looks the same on every map, light or dark, and has no colour of its own, because colours have a meaning on a chart, and a ring would say "fly over". A selected airspace is filled with the colour of its class. Its boundary keeps that colour, with a thin white edge at both sides, because the colour says what the airspace is.
- The mark is the last layer of the map (`selected_place`), so that it keeps to its place while the map moves, and the names and symbols around make room for it. No pin.
- The map moves only when a card or an edge hides the place, or when the pilot searched for it. Then the place goes to the middle of what the card leaves free.
- A page that is not about the map (Downloads, Account, Receivers) opens over the middle of it with `padPageSheet()`.
- ● Everything that is only looked at closes with `PadCloseButton` or, in a bar, `PadCloseItem`, at the trailing end. A page that is filled in ends with Cancel and Save.
- Coordinates are always written by `PadCopyableCoordinate`.

## States

- Empty, loading and failed look different and say what happened. Missing data is never drawn as a good value: "no advisories" needs an answer from the source.
- Keep showing the last good copy with its age when a refresh fails.
- A value that comes and goes, such as the distance from the aircraft, keeps its room and shows "–" (`PadMetric.usual`). Nothing below may move under the finger.
- A value that was assumed says so next to the value.
- ● Rows that may have nothing to open use `PadRowButton`. A disabled row is dimmed, and a dimmed hazard reads as one that does not count.
- ● A row that can be removed uses `padSwipeToRemove`. The app's accent colour would turn a plain Remove button blue.
- ● Ask before removing or replacing something in an alert with Cancel. A confirmation dialog on iPad points at the section it is attached to, not at the button.

## Motion and access

- Animate only a change the pilot caused.
- Every control has a spoken label; rows are read as one element.
- Check each screen in the largest accessibility text size and at half-width.
