import FlightDeckKit
import SwiftUI

/// A step that is asked about first, because Flight Service acts on it.
struct PadFilingConfirmation: Identifiable {
    let action: PadFilingAction
    let title: String
    let message: String
    let button: String
    var role: ButtonRole?

    var id: String { action.rawValue }

    init?(_ action: PadFilingAction, record: FlightPlanRecord, landingPlace: String) {
        self.action = action
        let plan = record.plan
        let name = plan.aircraftId.item7Code
        let trip = [plan.departure, plan.destination].map { $0?.icaoString ?? "unknown" }.joined(separator: " to ")
        switch action {
        case .file:
            title = "File this \(plan.flightRules.rawValue) flight plan?"
            message = Self.summary(of: plan, name: name, trip: trip)
            button = "File"
        case .cancel:
            title = "Cancel this flight plan?"
            message = "Flight Service drops the plan for \(name), \(trip). A cancelled plan cannot be used again."
            button = "Cancel flight plan"
            role = .destructive
        case .close:
            title = "Close this flight plan?"
            let place = landingPlace.isEmpty ? "" : " at \(landingPlace)"
            message = "This tells Flight Service that \(name) has landed safely\(place). Nobody will search for you after that."
            button = "Close flight plan"
        case .activate, .brief, .amend:
            return nil
        }
    }

    private static func summary(of plan: IcaoFlightPlan, name: String, trip: String) -> String {
        func shown(_ stored: String, _ kind: PadFilingFormat.Kind) -> String {
            let text = PadFilingFormat.shown(stored, as: kind)
            return PadFilingFormat.unit(of: text, as: kind).map { "\(text) \($0)" } ?? text
        }
        let departure = plan.departureSchedule.departureUtcUnix.map(PadFormat.zuluDay) ?? "no time"
        let people = plan.supplementary.personsOnBoard
        return [
            "\(name), \(trip)",
            "Departure \(departure), \(shown(plan.totalEet?.hhmmString ?? "", .duration)) en route",
            "\(shown(plan.cruisingLevel.icaoString, .level)), \(shown(plan.cruisingSpeed.icaoString, .speed))",
            "Fuel for \(shown(plan.supplementary.fuelEndurance?.hhmmString ?? "", .duration)), "
                + (people == "1" ? "1 person" : "\(people) people"),
            "The flight rules cannot be changed after filing.",
        ].joined(separator: "\n")
    }
}
