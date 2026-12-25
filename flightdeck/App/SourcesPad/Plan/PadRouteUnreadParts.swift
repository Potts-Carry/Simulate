import FlightDeckKit
import SwiftUI

/// Words of a route that no point stands for. They stay in the route text until the pilot takes them out.
struct PadRouteUnreadParts: View {
    let text: UnreadRouteText
    let waypoints: [FlightPlanWaypoint]
    let onRemove: (UnreadRouteText.Part) -> Void

    var body: some View {
        let parts = text.unresolved
        if !parts.isEmpty {
            ForEach(parts) { row($0) }
            PadStatusLabel(status: .caution, text: FlightPlanRustBridge.describeUnresolved(parts.map(\.text)))
                .padding(.horizontal, PadStyle.Space.large)
                .padding(.bottom, PadStyle.Space.medium)
                .frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    private func row(_ part: UnreadRouteText.Unresolved) -> some View {
        HStack(spacing: PadStyle.Space.medium) {
            VStack(alignment: .leading) {
                Text(part.text).font(.padCode)
                if let place = place(of: part.part) {
                    Text(place).font(.padDetail).foregroundStyle(.secondary)
                }
            }
            .accessibilityElement(children: .combine)
            Spacer(minLength: PadStyle.Space.medium)
            Button("Remove", role: .destructive) { onRemove(part.part) }
                .buttonStyle(.borderless)
                .frame(minHeight: PadStyle.target)
                .accessibilityLabel("Remove \(part.text) from the route")
        }
        .padRow()
    }

    private func place(of part: UnreadRouteText.Part) -> String? {
        text.point(before: part, in: waypoints).map { "In the route after \($0.ident)" }
    }
}
