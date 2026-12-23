import FlightDeckKit
import SwiftUI

/// Something the flight plan needs from the pilot at this phase of the flight.
struct PadPlanPrompt: View {
    let prompt: CockpitFplPhasePrompt
    let onAct: () -> Void
    let onDismiss: () -> Void

    var body: some View {
        let words = words
        PadMapNotice(isUrgent: words.status == .stop) {
            Image(systemName: words.symbol)
                .foregroundStyle(words.status == .stop ? AnyShapeStyle(.white) : AnyShapeStyle(words.status.tint))
                .accessibilityLabel(words.status.spoken)
            VStack(alignment: .leading, spacing: 0) {
                Text(words.title).font(.padDetail.weight(.semibold))
                if !words.detail.isEmpty { Text(words.detail).font(.padNote).opacity(0.8).lineLimit(2) }
            }
        } actions: {
            Button(words.action, action: onAct)
            Button(action: onDismiss) { Image(systemName: "xmark").frame(width: 32) }
                .accessibilityLabel("Not now")
        }
    }

    private struct Words {
        let status: PadStatus
        let symbol: String
        let title: String
        let detail: String
        let action: String
    }

    private var words: Words {
        switch prompt {
        case let .sarOverdue(_, route, airport):
            Words(
                status: .stop, symbol: PadStatus.stop.symbol, title: "Flight plan overdue, search may start",
                detail: Self.join(route, airport), action: "Close it"
            )
        case let .activateVfrOnTakeoff(_, route):
            Words(
                status: .note, symbol: "airplane.departure", title: "Activate the VFR flight plan?",
                detail: route, action: "Activate"
            )
        case let .closeVfrOnLanding(_, route, airport):
            Words(
                status: .caution, symbol: "airplane.arrival", title: "The VFR flight plan is still open",
                detail: Self.join(route, airport), action: "Close it"
            )
        case let .atcAmendmentReceived(_, label, changes):
            Words(
                status: .caution, symbol: "arrow.triangle.branch", title: "ATC amended the route",
                detail: changes.isEmpty ? label : changes.joined(separator: ", "), action: "Review"
            )
        case let .unfiledLocalChanges(_, canAmend, changes):
            Words(
                status: .caution, symbol: PadStatus.caution.symbol, title: "The filed plan does not have your changes",
                detail: changes.joined(separator: ", "), action: canAmend ? "Amend" : "Review"
            )
        case let .sendRouteToPanel(route):
            Words(
                status: .note, symbol: "antenna.radiowaves.left.and.right", title: "Send the route to the panel?",
                detail: route, action: "Send"
            )
        }
    }

    private static func join(_ route: String, _ airport: String?) -> String {
        airport.map { "\(route), at \($0)" } ?? route
    }
}

/// Charts or data that the map cannot show.
struct PadChartDataGaps: Equatable {
    let expired: [String]
    let missing: [String]
}

struct PadChartDataNotice: View {
    let gaps: PadChartDataGaps
    let onOpenDownloads: () -> Void
    let onDismiss: () -> Void

    var body: some View {
        PadMapNotice {
            PadStatusLabel(status: .caution, text: text)
        } actions: {
            Button("Downloads", action: onOpenDownloads)
            Button(action: onDismiss) { Image(systemName: "xmark").frame(width: 32) }
                .accessibilityLabel("Not now")
        }
    }

    private var text: String {
        if gaps.expired.isEmpty { return "\(Self.list(gaps.missing)) not downloaded" }
        return "\(Self.list(gaps.expired)) out of date and not shown"
    }

    private static func list(_ names: [String]) -> String { names.formatted(.list(type: .and)) }
}
