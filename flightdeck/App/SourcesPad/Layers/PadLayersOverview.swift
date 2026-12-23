import FlightDeckKit
import SwiftUI

/// The first page: chart, background, and a switch for everything drawn over them.
struct PadLayersOverview: View {
    @Bindable var controller: FlightDeckController
    @Binding var layers: PadLayerConfiguration
    @Binding var page: LayersSubmenuPage?
    let onOpenDownloads: () -> Void

    var body: some View {
        charts
        drawn
    }

    private var charts: some View {
        PadSection("Chart") {
            ForEach(EarthAeroChart.allCases) { chart in
                let problem = controller.dataPackStore.problem(with: chart)
                Button { layers.aeroChart = chart } label: {
                    HStack(spacing: PadStyle.Space.medium) {
                        PadRowLabel(
                            text: chart.words, detail: problem ?? (chart == .none ? nil : chart.coverage),
                            status: problem != nil && layers.aeroChart == chart ? .caution : nil
                        )
                        Spacer(minLength: PadStyle.Space.small)
                        if layers.aeroChart == chart {
                            Image(systemName: "checkmark").font(.headline).foregroundStyle(PadTheme.accent)
                        }
                    }
                    .padRow()
                }
                .buttonStyle(.plain)
                .accessibilityAddTraits(layers.aeroChart == chart ? .isSelected : [])
                PadDivider()
            }
            if controller.dataPackStore.problem(with: layers.aeroChart) != nil {
                Button("Open downloads", action: onOpenDownloads)
                    .font(.padBody)
                    .foregroundStyle(PadTheme.accent)
                    .padRow()
                PadDivider()
            } else if layers.hasActiveAeroChart {
                HStack(spacing: PadStyle.Space.medium) {
                    Text("Opacity").font(.padBody)
                    Slider(value: $layers.chartOpacity, in: 0.35...1, step: 0.05) { Text("Chart opacity") }
                        .tint(PadTheme.accent)
                }
                .padRow()
                PadDivider()
            }
            Picker("Background", selection: $layers.baseSurface) {
                ForEach(EarthBaseSurface.allCases) { Text($0.words).tag($0) }
            }
            .pickerStyle(.segmented)
            .padRow()
        }
    }

    private var drawn: some View {
        PadSection("On the map") {
            let points = controller.dataPackStore.problem(with: .faaNasrWaypoints)
            PadLayerPageSwitch(
                name: "Airports and navaids", detail: points ?? "Airways and fixes too", status: points.map { _ in .caution },
                isOn: $layers.aeroNavOverlay
            ) { open(.aeronautical) }
            PadDivider()
            let airspace = controller.dataPackStore.problem(with: .faaNasrAirspace)
            PadLayerPageSwitch(
                name: "Airspace", detail: airspace ?? layers.airspaceSummary, status: airspace.map { _ in .caution },
                isOn: $layers.airspace3D
            ) { open(.airspace) }
            PadDivider()
            PadLayerPageSwitch(name: "Weather", detail: layers.weatherSummary, isOn: $layers.isShowingWeather) { open(.weather) }
            PadDivider()
            PadLayerPageSwitch(name: "Traffic", detail: traffic, isOn: $layers.adsbTraffic) { open(.traffic) }
            PadDivider()
            PadSwitchRow(
                label: "Flight restrictions", detail: layers.noticesTfrVisible ? controller.graphicTfrStatus : "TFRs are hidden",
                status: layers.noticesTfrVisible ? nil : .caution, isOn: $layers.noticesTfrVisible
            )
            PadDivider()
            others
        }
    }

    @ViewBuilder
    private var others: some View {
        if controller.activeBriefing != nil {
            PadSwitchRow(label: "Briefing", detail: "Notices along the route", isOn: $layers.briefingOverlayVisible)
            PadDivider()
        }
        PadSwitchRow(label: "Planned route", isOn: $layers.flightPlanRoute)
        PadDivider()
        PadSwitchRow(label: "Runways and taxiways", isOn: $layers.airportSurface)
        PadDivider()
        if controller.pinnedMapPlate != nil {
            PadSwitchRow(label: "Approach plate", isOn: Binding {
                controller.pinnedPlateVisible
            } set: {
                controller.pinnedPlateVisible = $0
                layers.georeferencedPlateVisible = $0
            })
            PadDivider()
        }
        PadLayerPageSwitch(
            name: "Terrain", detail: layers.terrain3D ? "Raised" : "Flat", isOn: $layers.terrain3D
        ) { open(.terrain) }
    }

    private var traffic: String {
        guard layers.adsbTraffic else { return "Hidden" }
        let status = controller.panelStatus
        let total = max(status.totalTracks - status.omittedOwnshipTracks, 0)
        return total == 0 ? "No aircraft received" : "\(status.visibleTracks) of \(total) aircraft shown"
    }

    private func open(_ target: LayersSubmenuPage) {
        withAnimation(.snappy) { page = target }
    }
}
