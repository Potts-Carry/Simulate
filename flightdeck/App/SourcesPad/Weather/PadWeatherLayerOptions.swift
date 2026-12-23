import FlightDeckKit
import SwiftUI

extension PadLayerConfiguration {
    /// Weather on the map in a few words.
    var weatherSummary: String {
        let shown = [
            (weatherRadar, "Radar"), (windsAloft, "Winds"), (flightCategories, "Flight categories"),
            (weatherAdvisories, "Advisories"),
        ].filter(\.0).map(\.1)
        return !weather || shown.isEmpty ? "Off" : shown.joined(separator: ", ")
    }

    /// The switch for all weather. Switched on before anything was chosen, it starts with the radar.
    var isShowingWeather: Bool {
        get { weather }
        set {
            weather = newValue
            if newValue, !(weatherRadar || windsAloft || flightCategories || weatherAdvisories) { weatherRadar = true }
        }
    }
}

extension PadLayerConfiguration {
    /// Switches one kind of weather. While all weather is off, the kinds chosen earlier stay off.
    mutating func setWeather(_ layer: WritableKeyPath<PadLayerConfiguration, Bool>, isOn: Bool) {
        if isOn, !weather {
            (weatherRadar, windsAloft, flightCategories, weatherAdvisories) = (false, false, false, false)
        }
        self[keyPath: layer] = isOn
        weather = weatherRadar || windsAloft || flightCategories || weatherAdvisories
    }
}

/// Chooses weather for the map and says how fresh each part is.
struct PadWeatherLayerOptions: View {
    let controller: FlightDeckController
    @Binding var layers: PadLayerConfiguration

    var body: some View {
        TimelineView(.everyMinute) { timeline in
            PadSection {
                row("Radar", radar(now: timeline.date), \.weatherRadar)
                PadDivider()
                row("Winds at \(PadFormat.altitude(Double(controller.plannedCruiseAltitudeFt)))", winds, \.windsAloft)
                PadDivider()
                row("Flight categories", stations, \.flightCategories)
                PadDivider()
                row("SIGMETs and G-AIRMETs", advisories, \.weatherAdvisories)
            }
        }
    }

    private func row(
        _ name: String, _ state: String, _ layer: WritableKeyPath<PadLayerConfiguration, Bool>
    ) -> some View {
        PadSwitchRow(label: name, detail: state, isOn: Binding {
            layers.weather && layers[keyPath: layer]
        } set: { layers.setWeather(layer, isOn: $0) })
    }

    private func radar(now: Date) -> String {
        guard layers.weather, layers.weatherRadar else { return "Rain and snow over the United States" }
        if let problem = controller.radar.problem { return problem }
        guard let selected = controller.radar.selected else { return "Loading" }
        return PadFormat.age(since: Date(timeIntervalSince1970: Double(selected) / 1_000), now: now)
    }

    private var winds: String {
        let status = controller.planning.status(of: .windsAloft)
        if status.receipt == nil {
            return status.failure ?? "Shown around the planned route, once there is one"
        }
        return "Around the planned route, for \(PadFormat.zuluDay(controller.windsShownAtUnix))"
    }

    private var stations: String {
        describe(
            controller.mapReports.stations, count: controller.airmassSummary.stationReportCount,
            before: "Airports colored by ceiling and visibility", some: { "\($0) airport reports" },
            none: "No reports in this area"
        )
    }

    private var advisories: String {
        describe(
            controller.mapReports.advisories, count: controller.airmassSummary.advisoryCount,
            before: "Areas of hazardous weather in effect now", some: { "\($0) in effect now" },
            none: "None in effect"
        )
    }

    private func describe(
        _ state: MapReports.State, count: Int, before: String, some: (Int) -> String, none: String
    ) -> String {
        switch state {
        case let .failed(reason): reason
        case .loading: "Loading"
        case .received: count == 0 ? none : some(count)
        case .notAsked: count == 0 ? before : some(count)
        }
    }
}
