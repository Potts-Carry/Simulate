import FlightDeckKit
import SwiftUI

/// Charts of one airport, one kind at a time.
struct PadProcedureChartList: View {
    let airport: String?
    let charts: [ProcedurePlateDescriptor]
    /// No chart of any airport has been downloaded.
    let isLibraryEmpty: Bool
    let isOnMap: (ProcedurePlateDescriptor) -> Bool
    let onOpen: (ProcedurePlateDescriptor) -> Void
    let onPin: (ProcedurePlateDescriptor) -> Void

    @State private var chosenKind: ProcedurePlateKind?

    private static let order: [ProcedurePlateKind] = [.airportDiagram, .departure, .arrival, .approach]

    private var kinds: [ProcedurePlateKind] {
        Self.order.filter { kind in charts.contains { $0.kind == kind } }
    }

    private var kind: ProcedurePlateKind? {
        chosenKind.flatMap { kinds.contains($0) ? $0 : nil } ?? kinds.first
    }

    var body: some View {
        if isLibraryEmpty {
            PadPlaceholder(kind: .empty, title: "No charts on this \(PadDevice.name)", message: "Get them in Downloads.")
        } else if let kind {
            PadMenuRow(
                label: "Kind", selection: Binding(get: { kind }, set: { chosenKind = $0 })
            ) {
                ForEach(kinds) { kind in
                    Text(Self.title(kind)).tag(kind)
                }
            }
            ForEach(charts.filter { $0.kind == kind }.groupedBySource()) { source in
                PadDivider()
                header(source)
                ForEach(Array(source.charts.enumerated()), id: \.element.id) { index, chart in
                    if index > 0 { PadDivider() }
                    PadChartRow(
                        chart: chart, isOnMap: isOnMap(chart), onOpen: { onOpen(chart) }, onShowOnMap: { onPin(chart) }
                    )
                }
            }
        } else {
            PadPlaceholder(
                kind: .empty,
                title: "No charts for \(airport ?? "this airport") on this \(PadDevice.name)",
                message: "Get them in Downloads."
            )
        }
    }

    private static func title(_ kind: ProcedurePlateKind) -> String {
        switch kind {
        case .airportDiagram: "Airport diagram"
        case .departure: "Departures"
        case .arrival: "Arrivals"
        case .approach: "Approaches"
        }
    }

    private func header(_ source: ChartSourceGroup) -> some View {
        Text(source.name)
            .font(.padNote)
            .foregroundStyle(.secondary)
            .padding(.horizontal, PadStyle.Space.large)
            .padding(.top, PadStyle.Space.medium)
            .accessibilityLabel("Charts from \(source.name)")
            .accessibilityAddTraits(.isHeader)
    }
}
