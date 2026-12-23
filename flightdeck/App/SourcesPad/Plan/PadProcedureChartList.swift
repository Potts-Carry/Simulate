import FlightDeckKit
import SwiftUI

/// Charts of one airport, one kind at a time.
struct PadProcedureChartList: View {
    let airport: String?
    let charts: [ProcedurePlateDescriptor]
    /// No chart of any airport has been downloaded.
    let isLibraryEmpty: Bool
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
            PadPlaceholder(kind: .empty, title: "No charts on this iPad", message: "Get them in Downloads.")
        } else if let kind {
            PadMenuRow(
                label: "Kind", selection: Binding(get: { kind }, set: { chosenKind = $0 })
            ) {
                ForEach(kinds) { kind in
                    Text(Self.title(kind)).tag(kind)
                }
            }
            ForEach(charts.filter { $0.kind == kind }) { chart in
                PadDivider()
                row(chart)
            }
        } else {
            PadPlaceholder(
                kind: .empty,
                title: "No charts for \(airport ?? "this airport") on this iPad",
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

    private func row(_ chart: ProcedurePlateDescriptor) -> some View {
        HStack(spacing: 0) {
            Button { onOpen(chart) } label: {
                Text(chart.title)
                    .font(.padBody)
                    .multilineTextAlignment(.leading)
                    .padRow()
            }
            .buttonStyle(.plain)
            .accessibilityHint("Opens the chart")
            if chart.supportsMapOverlay {
                Button { onPin(chart) } label: {
                    Image(systemName: "map")
                        .font(.padBody)
                        .foregroundStyle(PadTheme.accent)
                        .frame(minWidth: PadStyle.target, minHeight: PadStyle.target)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .padding(.trailing, PadStyle.Space.small)
                .accessibilityLabel("Show \(chart.title) on the map")
            }
        }
    }
}
