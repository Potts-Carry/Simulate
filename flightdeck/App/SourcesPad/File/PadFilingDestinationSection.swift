import FlightDeckKit
import SwiftUI

/// Destination, time en route and alternates: Item 16.
struct PadFilingDestinationSection: View {
    let model: PadFilingModel
    let state: FlightPlanFormState
    let focus: FocusState<PadFilingField?>.Binding

    private var plan: IcaoFlightPlan { state.record.plan }

    var body: some View {
        PadSection("Destination") {
            PadFilingGroupProblems(model: model, group: .destination)
            PadFilingTextRow(
                model: model, field: .destination, focus: focus,
                detail: PadFilingPlaceName.of(plan.destination, controller: model.controller)
            )
            if state.requiresDestField18 {
                PadDivider()
                PadFilingTextRow(model: model, field: .entry(.dest), focus: focus)
            }
            PadDivider()
            PadFilingTextRow(model: model, field: .totalEet, focus: focus)
            suggestedTime
            PadDivider()
            alternate(.alternate1, airport: .alternate1, route: .alternate1Route, place: plan.alternate1)
            if state.requiresAltnField18 {
                PadDivider()
                PadFilingTextRow(model: model, field: .entry(.altn), focus: focus)
            }
            if plan.alternate1 != nil || plan.alternate2 != nil {
                PadDivider()
                alternate(.alternate2, airport: .alternate2, route: .alternate2Route, place: plan.alternate2)
            }
        }
    }

    @ViewBuilder
    private var suggestedTime: some View {
        if let minutes = model.plannedMinutesEnRoute, minutes != plan.totalEet.map({ Int($0.totalMinutes) }) {
            let shown = PadFormat.duration(Double(minutes) * 60)
            PadDivider()
            PadActionRow(title: "Use \(shown) from the planned route", detail: windNote) {
                let stored = String(format: "%02d%02d", min(minutes / 60, 99), minutes % 60)
                model.replace(.totalEet, with: stored)
            }
        }
    }

    private var windNote: String? {
        model.plannedLog().map {
            switch $0.windCoverage {
            case .full: "With the forecast winds"
            case .partial: "With forecast winds on part of the route"
            case .none: "In still air, because the wind forecast has not been received"
            }
        }
    }

    @ViewBuilder
    private func alternate(
        _ slot: PlanSlotId, airport: PadFilingField, route: PadFilingField, place: AerodromeLocation?
    ) -> some View {
        PadFilingTextRow(
            model: model, field: airport, focus: focus,
            detail: distance(to: slot) ?? PadFilingPlaceName.of(place, controller: model.controller)
        )
        if let place {
            PadDivider()
            PadFilingTextRow(model: model, field: route, focus: focus)
            PadFilingUnknownPoints(model: model, slot: slot)
            PadDivider()
            PadActionRow(
                title: "Plan a diversion to \(place.icaoString)",
                detail: "Goes to the standby route. The active route stays as it is."
            ) { model.divert(to: slot) }
        }
    }

    private func distance(to slot: PlanSlotId) -> String? {
        guard let log = model.plannedLog(for: slot), log.distanceNm > 0.1 else { return nil }
        let distance = String(format: "%.0f NM", log.distanceNm)
        let parts = [distance, PadFormat.duration(log.eteS), PadFormat.gallons(log.fuel.tripGal)]
        return parts.joined(separator: ", ") + " from the destination"
    }
}
