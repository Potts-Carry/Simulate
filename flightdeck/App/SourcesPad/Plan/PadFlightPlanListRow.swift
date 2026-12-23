import FlightDeckKit
import SwiftUI

/// One saved plan: where it goes, how far it is, and what needs the pilot.
struct PadFlightPlanListRow: View {
    let item: FlightPlanListItemView
    /// The plan on the map now.
    var isOpen = false

    var body: some View {
        VStack(alignment: .leading, spacing: PadStyle.Space.tight) {
            HStack(alignment: .firstTextBaseline, spacing: PadStyle.Space.medium) {
                Text(item.routeTitle).font(.padSection)
                Spacer(minLength: PadStyle.Space.small)
                state
            }
            Text(facts).font(.padDetail).foregroundStyle(.secondary)
            ForEach(Array(notes.enumerated()), id: \.offset) { _, note in
                PadStatusLabel(status: note.status, text: note.text)
            }
            ForEach(item.alerts) { alert in
                PadStatusLabel(
                    status: alert.kind.isHighPriority ? .stop : .caution,
                    text: "\(alert.kind.displayName), received \(PadFormat.zuluDay(alert.receivedAtUnix)). \(alert.summary)"
                )
            }
        }
        .multilineTextAlignment(.leading)
        .frame(maxWidth: .infinity, alignment: .leading)
        .contentShape(Rectangle())
        .accessibilityElement(children: .combine)
    }

    @ViewBuilder
    private var state: some View {
        switch item.statusBadge {
        case .overdue: PadStatusLabel(status: .stop, text: "Overdue")
        case .active: PadStatusLabel(status: .good, text: "In flight")
        case .proposed: PadStatusLabel(status: .good, text: "Filed")
        case .draft: plain("Not filed")
        case .closed: plain("Closed")
        case .cancelled: plain("Cancelled")
        }
    }

    private func plain(_ text: String) -> some View {
        Text(text).font(.padDetail).foregroundStyle(.secondary)
    }

    private var facts: String {
        [
            item.aircraftId, item.flightRules.rawValue,
            item.beaconCode.flatMap { $0.isEmpty ? nil : "squawk \($0)" },
            item.providerPlanId.flatMap { $0.isEmpty ? nil : "filing number \($0)" },
            isOpen ? "open now" : "changed \(PadFormat.zuluDay(item.updatedAtUnix))",
        ].compactMap { $0 }.filter { !$0.isEmpty }.joined(separator: ", ")
    }

    private var notes: [PadProblem] {
        var notes: [PadProblem] = []
        if item.statusBadge == .overdue {
            notes.append(PadProblem(status: .stop, text: "Close it now if you are safe. Flight Service searches for overdue aircraft."))
        }
        if item.requiresArrivalLocationOnClose {
            notes.append(PadProblem(status: .stop, text: "Closing it needs the place where you landed."))
        }
        if item.hasUnfiledLocalChanges {
            notes.append(PadProblem(status: .caution, text: "Changed here since it was filed"))
        }
        if item.hasStandby {
            notes.append(
                item.standbyIsAtcAmendment
                    ? PadProblem(status: .caution, text: "ATC sent a new route, which is on standby")
                    : PadProblem(status: .note, text: "Has a standby route")
            )
        }
        return notes
    }
}
