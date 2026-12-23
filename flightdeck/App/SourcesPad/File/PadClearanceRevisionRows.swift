import FlightDeckKit
import SwiftUI

/// What ATC changed since the clearance this one replaces.
struct PadClearanceRevisionRows: View {
    let diff: ClearanceRevisionDiff?

    var body: some View {
        if let diff {
            PadDivider()
            VStack(alignment: .leading, spacing: PadStyle.Space.tight) {
                Text(diff.wasAcknowledged ? "Changed since you accepted" : "Changed since the first message")
                    .font(.padBody)
                if diff.routeChanged {
                    HStack(alignment: .firstTextBaseline, spacing: PadStyle.Space.tight) {
                        Text("Route:")
                        PadClearanceWords.marked(diff.route)
                    }
                    .accessibilityElement(children: .ignore)
                    .accessibilityLabel("Route: \(PadClearanceWords.spoken(diff.route))")
                }
                ForEach(Array(diff.changes.enumerated()), id: \.offset) { _, change in
                    Text("\(PadClearanceWords.name(of: change.field)): \(change.before ?? "none") → \(change.after ?? "none")")
                }
            }
            .font(.padDetail)
            .padRow()
        }
    }
}
