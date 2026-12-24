import FlightDeckKit
import SwiftUI

/// The state of a plan in words.
struct PadFilingStatusWords {
    let title: String
    let detail: String
    let symbol: String
    let tint: Color
    /// Nothing more can happen to this plan.
    let isOver: Bool

    init(_ state: FlightPlanFormState) {
        let plan = state.record.plan
        let rules = plan.flightRules.rawValue
        var over = false
        switch state.record.filing {
        case .draft:
            title = state.dcFrz?.headline?.title ?? "Not filed"
            detail = state.dcFrz?.headline?.detail ?? Self.trip(plan)
            symbol = "doc.text"
            tint = PadTheme.label
        case let .filed(meta):
            switch meta.status {
            case .proposed:
                title = "Filed"
                detail = plan.flightRules == .vfr
                    ? "\(Self.trip(plan)). Activate the plan when you take off."
                    : "\(Self.trip(plan)). Get your clearance before departure."
                symbol = PadStatus.good.symbol
                tint = PadStatus.good.tint
            case .active:
                title = "In flight"
                detail = plan.flightRules == .vfr
                    ? "Close the plan after landing, or Flight Service starts to search for you."
                    : "ATC closes an IFR plan after landing at an airport with a tower. Elsewhere, close it by phone or radio."
                symbol = "airplane"
                tint = PadStatus.good.tint
            case .overdue:
                title = "Overdue"
                detail = meta.sarActive
                    ? "Flight Service is searching for you. Close the plan now if you are safe."
                    : "Close the plan now if you are safe, before Flight Service starts to search."
                symbol = PadStatus.stop.symbol
                tint = PadStatus.stop.tint
            case .closed:
                title = "Closed"
                detail = meta.closeArrivalLocation.map { "Landed at \($0)" } ?? "This \(rules) flight is complete."
                symbol = "checkmark.circle"
                tint = PadTheme.label
                over = true
            case .cancelled:
                title = "Cancelled"
                detail = "Flight Service no longer has this plan."
                symbol = "xmark.circle"
                tint = PadTheme.label
                over = true
            }
        }
        isOver = over
    }

    private static func trip(_ plan: IcaoFlightPlan) -> String {
        guard let departure = plan.departure, let destination = plan.destination else { return "Route not complete" }
        let time = plan.departureSchedule.departureUtcUnix.map { ", \(PadFormat.zuluDay($0))" } ?? ""
        return "\(plan.flightRules.rawValue), \(departure.icaoString) → \(destination.icaoString)\(time)"
    }
}
