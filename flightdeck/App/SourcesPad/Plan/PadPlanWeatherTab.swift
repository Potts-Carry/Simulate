import FlightDeckKit
import SwiftUI

/// Weather for the flight: at the airports when it is there, and along its path.
struct PadPlanWeatherTab: View {
    let controller: FlightDeckController
    let slot: PlanSlotId
    @Binding var layers: PadLayerConfiguration
    @Binding var presented: PadPlanPresentation?
    let onBriefingLoaded: (LeidosBriefingBundle) -> Void

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: PadStyle.Space.section) {
                if let evaluation = controller.planEvaluation(for: slot) {
                    PadPlanAirportWeather(role: "Departure", outlook: evaluation.departure)
                    PadPlanAirportWeather(
                        role: "Destination", outlook: evaluation.destination, daylight: evaluation.arrivalDaylight
                    )
                    if let alternate = evaluation.alternate {
                        PadPlanAirportWeather(role: "Alternate", outlook: alternate)
                    }
                    PadPlanAdvisoriesSection(
                        hazards: evaluation.profile.hazards, coverage: evaluation.advisoryCoverage,
                        sources: [.sigmets, .gairmets].map(controller.planning.status(of:))
                    )
                    PadPlanAirAloftSection(
                        evaluation: evaluation, status: controller.planning.status(of: .windsAloft)
                    )
                    PadPlanReportsSection(
                        reports: evaluation.pilotReports, status: controller.planning.status(of: .pilotReports)
                    )
                } else {
                    PadSection {
                        PadPlaceholder(
                            kind: .empty, title: "No route yet",
                            message: "Weather appears here when the route has a departure and a destination."
                        )
                    }
                }
                PadPlanMapWeatherSection(layers: $layers)
                PadSection("Flight Service") {
                    PadPlanBriefingRow(
                        controller: controller, presented: $presented, onBriefingLoaded: onBriefingLoaded
                    )
                }
                PadPlanWeatherSources(controller: controller)
            }
            .padding(.horizontal, PadStyle.Space.large)
            .padding(.vertical, PadStyle.Space.medium)
        }
        .refreshable { await controller.refreshPlan(forceWeather: true) }
    }
}

/// Weather drawn on the map behind this sheet.
private struct PadPlanMapWeatherSection: View {
    @Binding var layers: PadLayerConfiguration

    var body: some View {
        PadSection("On the map") {
            toggle("Radar", \.weatherRadar)
            PadDivider()
            toggle("Winds at cruise altitude", \.windsAloft)
            PadDivider()
            toggle("Airport flight categories", \.flightCategories)
            PadDivider()
            toggle("SIGMETs and G-AIRMETs", \.weatherAdvisories)
        }
    }

    private func toggle(_ name: String, _ layer: WritableKeyPath<PadLayerConfiguration, Bool>) -> some View {
        Toggle(name, isOn: Binding {
            layers.weather && layers[keyPath: layer]
        } set: { isOn in
            // The master switch hides every weather layer, so turning one on must not leave it off.
            if isOn, !layers.weather {
                layers.weather = true
                layers.weatherRadar = false
                layers.windsAloft = false
                layers.flightCategories = false
                layers.weatherAdvisories = false
            }
            layers[keyPath: layer] = isOn
        })
        .font(.padBody)
        .padRow()
    }
}

/// Where each product came from and how old it is.
private struct PadPlanWeatherSources: View {
    let controller: FlightDeckController

    var body: some View {
        PadSection("Sources") {
            TimelineView(.everyMinute) { timeline in
                VStack(spacing: 0) {
                    ForEach(controller.planning.weather) { product in
                        if product.id != controller.planning.weather.first?.id { PadDivider() }
                        PadValueRow(
                            label: product.product.label,
                            value: product.receipt.map { PadFormat.age(since: $0.fetchedAt, now: timeline.date) } ?? "Not received",
                            detail: detail(of: product),
                            status: product.failure == nil ? nil : .caution
                        )
                    }
                }
            }
        } accessory: {
            if controller.planning.isLoadingWeather {
                PadSpinner()
            } else {
                Button("Update") { Task { await controller.refreshPlan(forceWeather: true) } }.font(.padDetail)
            }
        }
    }

    private func detail(of product: WeatherProductStatus) -> String? {
        if let failure = product.failure { return failure }
        guard let receipt = product.receipt else { return nil }
        return receipt.isStale ? "\(receipt.source), older than usual" : receipt.source
    }
}
