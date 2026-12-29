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
- Glass belongs to controls that float over the map, not to content in sheets.

## States

- Empty, loading and failed look different and say what happened. Missing data is never drawn as a good value: "no advisories" needs an answer from the source.
- Keep showing the last good copy with its age when a refresh fails.
- A value that was assumed says so next to the value.
- ● Rows that may have nothing to open use `PadRowButton`. A disabled row is dimmed, and a dimmed hazard reads as one that does not count.
- ● A row that can be removed uses `padSwipeToRemove`. The app's accent colour would turn a plain Remove button blue.
- ● Ask before removing or replacing something in an alert with Cancel. A confirmation dialog on iPad points at the section it is attached to, not at the button.

## Motion and access

- Animate only a change the pilot caused.
- Every control has a spoken label; rows are read as one element.
- Check each screen in the largest accessibility text size and at half-width.
