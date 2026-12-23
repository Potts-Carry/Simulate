import FlightDeckKit
import SwiftUI

/// Name, kind, altitudes and control frequency of an airspace, for a list.
struct PadAirspaceRowLabel: View {
    let airspace: InspectedAirspace
    /// The map shows its outline.
    var selected = false
    var showNote = false

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            // Beside a long name the frequency would leave it only a few letters per line.
            ViewThatFits(in: .horizontal) {
                HStack(alignment: .firstTextBaseline, spacing: PadStyle.Space.medium) {
                    name.lineLimit(1)
                    Spacer(minLength: 0)
                    frequency
                }
                VStack(alignment: .leading, spacing: 2) {
                    name
                    frequency
                }
            }
            if let state = airspace.restrictionState {
                PadStatusLabel(status: state.status, text: state.text)
            }
            Text("\(airspace.kindTitle), \(PadAirspaceWords.continued(airspace.altitudeSummary))").font(.padDetail)
            Group {
                if !airspace.agency.isEmpty { Text(airspace.agency) }
                if showNote, let note = airspace.remarkLines.first { Text(note).lineLimit(2) }
            }
            .font(.padNote)
            .foregroundStyle(.secondary)
            if selected {
                Label("Outlined on the map", systemImage: "checkmark")
                    .font(.padNote)
                    .foregroundStyle(PadTheme.accent)
            }
        }
        .multilineTextAlignment(.leading)
        .fixedSize(horizontal: false, vertical: true)
        .accessibilityElement(children: .combine)
    }

    private var name: some View { Text(airspace.name).font(.padBody) }

    @ViewBuilder
    private var frequency: some View {
        if !airspace.isFlightRestriction, let control = airspace.controlFrequency?.displayFrequency, !control.isEmpty {
            Text(control).font(.padValue).foregroundStyle(.secondary).fixedSize()
        }
    }
}
