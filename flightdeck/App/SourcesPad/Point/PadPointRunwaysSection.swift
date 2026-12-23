import FlightDeckKit
import SwiftUI

/// Runways with the wind on each, for choosing the one to arrive on.
struct PadPointRunwaysSection: View {
    let controller: FlightDeckController
    let point: NavigationPoint
    let airport: ResolvedAirport?
    let report: AirportWeatherSnapshot?
    /// Weather expected when the flight is at this airport.
    let outlook: AirportOutlook?
    let closureCount: Int
    let onOpenNotices: () -> Void
    let onChoose: (PadPointRunway) -> Void

    @Environment(\.dynamicTypeSize) private var textSize
    private enum WindTime: Hashable { case now, flight }
    @State private var windTime = WindTime.flight
    @State private var asksAbout: PadPointRunway?

    private static let purpose = "Tap the runway you will arrive on. The final approach and the 3D view use it."

    var body: some View {
        let runways = PadPointRunway.all(
            at: airport, named: airport?.runways ?? point.runways,
            radiusMeters: controller.bodyParameters.renderRadiusMeters
        )
        PadSection("Runways", note: runways.isEmpty ? nil : Self.purpose) {
            if closureCount > 0 {
                closures
                PadDivider()
            }
            if runways.isEmpty {
                PadPlaceholder(kind: .empty, title: "No runways known for \(point.identifier)")
            } else {
                windRows
                let best = mostHeadwind(runways)
                ForEach(runways) { runway in
                    PadDivider()
                    row(runway, isBest: runway.id == best)
                }
            }
        }
        .confirmationDialog(
            "Make \(point.identifier) the destination?",
            isPresented: Binding { asksAbout != nil } set: { if !$0 { asksAbout = nil } },
            titleVisibility: .visible, presenting: asksAbout
        ) { runway in
            Button("Arrive at \(point.identifier) on runway \(runway.ident)") { onChoose(runway) }
        } message: { _ in
            Text("The route now ends at \(destination?.ident ?? "another airport").")
        }
    }

    private var closures: some View {
        Button(action: onOpenNotices) {
            HStack {
                PadStatusLabel(
                    status: .caution, text: closureCount == 1 ? "1 closure in effect" : "\(closureCount) closures in effect"
                )
                Spacer(minLength: PadStyle.Space.medium)
                PadDisclosure()
            }
            .padRow()
        }
        .buttonStyle(.plain)
        .accessibilityHint("Shows the notices")
    }

    // MARK: - Wind

    private var forecast: PadRunwayWind? { outlook?.forecast.map { PadRunwayWind($0.expected.prevailing) } }

    private var observed: (wind: PadRunwayWind, at: String?)? {
        if let report { return (PadRunwayWind(report), report.observedAt().map { PadFormat.zulu($0) }) }
        return outlook?.observed.map { (PadRunwayWind($0.conditions), PadFormat.zulu($0.observedUnix)) }
    }

    /// The wind of the chosen time, or of the other one when only that is known.
    private var wind: (wind: PadRunwayWind, source: String?)? {
        let now = observed.map { (wind: $0.wind, source: $0.at.map { "Reported \($0)" }) }
        let then = forecast.map { (wind: $0, source: outlook.map { "Forecast for \(PadFormat.zulu($0.atUnix))" }) }
        return windTime == .flight ? then ?? now : now ?? then
    }

    @ViewBuilder
    private var windRows: some View {
        if let outlook, forecast != nil, observed != nil {
            Picker("Wind", selection: $windTime) {
                Text("Now").tag(WindTime.now)
                Text("At \(PadFormat.zulu(outlook.atUnix))").tag(WindTime.flight)
            }
            .pickerStyle(.segmented)
            .padRow()
            PadDivider()
        }
        PadReportValueRow(label: "Wind", value: wind?.wind.words ?? "Not known", detail: wind?.source)
    }

    /// Below 2 kt the difference between the runways says nothing.
    private func mostHeadwind(_ runways: [PadPointRunway]) -> String? {
        guard let wind = wind?.wind else { return nil }
        let along = runways.compactMap { runway in runway.components(of: wind).map { (runway.id, $0.headwindKt) } }
        return along.max { $0.1 < $1.1 }.flatMap { $0.1 >= 2 ? $0.0 : nil }
    }

    // MARK: - Rows

    private func row(_ runway: PadPointRunway, isBest: Bool) -> some View {
        let isChosen = isDestination && controller.destinationRunway == runway.ident
        let components = wind.flatMap { runway.components(of: $0.wind) }
        let detail = [runway.size, isBest ? "Most headwind" : nil].compactMap { $0 }.joined(separator: "\n")
        return Button { choose(runway) } label: {
            HStack(spacing: PadStyle.Space.medium) {
                let label = PadRowLabel(text: "Runway \(runway.ident)", detail: detail.isEmpty ? nil : detail)
                if textSize.isAccessibilitySize {
                    VStack(alignment: .leading, spacing: PadStyle.Space.tight) {
                        label
                        if let components { PadRunwayWindLabel(components: components) }
                    }
                    Spacer(minLength: 0)
                } else {
                    label
                    Spacer(minLength: PadStyle.Space.small)
                    if let components { PadRunwayWindLabel(components: components) }
                }
                Image(systemName: isChosen ? "checkmark.circle.fill" : "circle")
                    .foregroundStyle(PadTheme.accent)
                    .accessibilityHidden(true)
            }
            .padRow()
            .accessibilityElement(children: .combine)
            .accessibilityAddTraits(isChosen ? .isSelected : [])
        }
        .buttonStyle(.plain)
    }

    private var destination: FlightPlanWaypoint? {
        let route = controller.flightPlanWaypoints.filter { !$0.isMissedApproach }
        return route.count >= 2 && route.last?.kind == .airport ? route.last : nil
    }

    private var isDestination: Bool { destination?.ident == point.identifier }

    /// A tap on a runway must not take another destination off the route unasked.
    private func choose(_ runway: PadPointRunway) {
        if destination != nil, !isDestination { asksAbout = runway } else { onChoose(runway) }
    }
}

private struct PadRunwayWindLabel: View {
    let components: PadPointRunway.Components
    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        let isBelowName = textSize.isAccessibilitySize
        HStack(alignment: .firstTextBaseline, spacing: PadStyle.Space.small) {
            if components.headwindKt < -3 {
                Image(systemName: PadStatus.caution.symbol)
                    .foregroundStyle(PadStatus.caution.tint)
                    .accessibilityHidden(true)
            }
            VStack(alignment: isBelowName ? .leading : .trailing, spacing: 2) {
                Text(abs(components.headwindKt) < 0.5 ? "No headwind" : PadFormat.headwind(components.headwindKt))
                if abs(components.fromRightKt) >= 0.5 {
                    Text(String(
                        format: "%.0f kt from the %@", abs(components.fromRightKt),
                        components.fromRightKt > 0 ? "right" : "left"
                    ))
                }
            }
            .multilineTextAlignment(isBelowName ? .leading : .trailing)
        }
        .font(.padDetail)
        .foregroundStyle(.secondary)
    }
}
