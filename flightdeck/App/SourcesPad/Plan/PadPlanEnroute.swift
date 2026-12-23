import FlightDeckKit
import SwiftUI

extension PlanProfile.Hazard.Kind {
    var words: String {
        switch self {
        case .convection: "Thunderstorms"
        case .icing: "Icing"
        case .turbulence: "Turbulence"
        case .instrumentConditions: "Low ceilings or visibility"
        case .mountainObscuration: "Mountains obscured"
        case .lowLevelWindShear: "Low-level wind shear"
        case .strongSurfaceWind: "Strong surface wind"
        case .volcanicAsh: "Volcanic ash"
        case .other: "Hazard"
        }
    }

    var symbol: String {
        switch self {
        case .convection: "cloud.bolt.rain"
        case .icing: "snowflake"
        case .turbulence, .lowLevelWindShear, .strongSurfaceWind: "wind"
        case .instrumentConditions: "cloud.fog"
        case .mountainObscuration: "mountain.2"
        case .volcanicAsh: "smoke"
        case .other: "exclamationmark.triangle"
        }
    }
}

extension PlanProfile.Hazard {
    var place: String {
        if onPath { return "On your path" }
        return abeam?.words ?? "Above or below your path"
    }

    /// True for one without any height, which is drawn as a line on the ground.
    var isAtSurface: Bool { hazard == .strongSurfaceWind }
}

/// SIGMETs and G-AIRMETs in the corridor along the route. Says "none" only when what was received
/// covers the whole flight.
struct PadPlanAdvisoriesSection: View {
    let hazards: [PlanProfile.Hazard]
    let coverage: AdvisoryCoverage
    let sources: [WeatherProductStatus]

    var body: some View {
        PadSection("Advisories along the route") {
            ForEach(hazards) { hazard in
                if hazard.id != hazards.first?.id { PadDivider(inset: PadPlanFindingRow.textInset) }
                PadPlanHazardRow(hazard: hazard)
            }
            if hazards.isEmpty || coverage != .complete {
                if !hazards.isEmpty { PadDivider() }
                state
            }
        }
    }

    @ViewBuilder
    private var state: some View {
        if let failed = sources.first(where: { $0.failure != nil }) {
            PadPlaceholder(
                kind: .failed, title: "\(failed.product.label) could not be loaded",
                message: "There may be advisories that are not shown. \(failed.failure ?? "")"
            )
        } else if sources.contains(where: { $0.receipt == nil }) {
            PadPlaceholder(kind: .loading, title: "Loading advisories")
        } else {
            switch coverage {
            case .complete:
                PadPlaceholder(kind: .empty, title: "None for the time of this flight")
            case .notIssuedYet:
                PadPlaceholder(
                    kind: .empty, title: "G-AIRMETs are not issued for this time yet",
                    message: "Check again within 12 hours of departure."
                )
            case .noSigmets, .missingGairmets:
                PadPlaceholder(
                    kind: .failed, title: "Advisories are missing for this flight",
                    message: "There may be hazards that are not shown. Refresh the weather."
                )
            }
        }
    }
}

private struct PadPlanHazardRow: View {
    let hazard: PlanProfile.Hazard
    @State private var showsText = false

    var body: some View {
        Button { withAnimation(.snappy) { showsText.toggle() } } label: {
            HStack(alignment: .firstTextBaseline, spacing: PadStyle.Space.medium) {
                Image(systemName: hazard.hazard.symbol)
                    .foregroundStyle(hazard.onPath ? PadTheme.caution : .secondary)
                    .frame(width: PadPlanFindingRow.symbolWidth)
                    .accessibilityHidden(true)
                VStack(alignment: .leading, spacing: 2) {
                    Text(hazard.hazard.words).font(.padBody)
                    Text(
                        "\(hazard.place), \(hazard.limits), "
                            + "\(PadPlanWords.stretch(from: hazard.startNm, to: hazard.endNm).lowercasedFirst) from departure"
                    )
                    .font(.padDetail)
                    .foregroundStyle(.secondary)
                    Text("\(hazard.name), until \(PadFormat.zuluDay(hazard.toUnix))")
                        .font(.padNote)
                        .foregroundStyle(.secondary)
                    if showsText, let text = hazard.text {
                        Text(text).font(.padCode).textSelection(.enabled).padding(.top, PadStyle.Space.small)
                    }
                }
                .multilineTextAlignment(.leading)
                Spacer(minLength: PadStyle.Space.small)
                if hazard.text != nil { PadDisclosure(isOpen: showsText) }
            }
            .padRow()
        }
        .buttonStyle(.plain)
        .disabled(hazard.text == nil)
    }
}

/// Wind and temperature at cruise altitude, and the freezing level.
struct PadPlanAirAloftSection: View {
    let evaluation: PlanEvaluation
    let status: WeatherProductStatus

    var body: some View {
        PadSection("Aloft", note: note) {
            if evaluation.log.windCoverage == .none {
                if let failure = status.failure {
                    PadPlaceholder(kind: .failed, title: "Winds could not be loaded", message: failure)
                } else {
                    PadPlaceholder(kind: .loading, title: "Loading winds")
                }
            } else {
                if let mean = evaluation.log.meanHeadwindKt {
                    PadValueRow(label: "Average on the route", value: PadFormat.headwind(mean))
                    PadDivider()
                }
                if let strongest {
                    PadValueRow(
                        label: "Strongest at your altitude",
                        value: "\(PadFormat.course(strongest.fromTrueDeg)) \(String(format: "%.0f kt", strongest.speedKt))",
                        detail: PadFormat.temperature(strongest.temperatureC)
                    )
                    PadDivider()
                }
                PadValueRow(label: "Freezing level", value: freezing)
            }
        }
    }

    private var strongest: NavLog.Wind? {
        evaluation.log.legs.compactMap(\.wind).max { $0.speedKt < $1.speedKt }
    }

    private var freezing: String {
        let heights = evaluation.profile.freezingLevel.map { ($0.altitudeFt / 100).rounded() * 100 }
        guard let low = heights.min(), let high = heights.max() else { return "Above the forecast levels" }
        if high < 100 { return "At the surface" }
        if high - low < 300 { return PadFormat.msl(high) }
        return "\(low < 100 ? "Surface" : PadFormat.altitude(low)) to \(PadFormat.msl(high))"
    }

    private var note: String? {
        evaluation.log.winds.map {
            "\($0.model), made \(PadFormat.zuluDay($0.cycleUnix)), "
                + "for \(PadFormat.zulu($0.firstValidUnix)) to \(PadFormat.zulu($0.lastValidUnix)). Wind directions are true."
        }
    }
}

/// What other pilots reported near the route.
struct PadPlanReportsSection: View {
    let reports: [NearbyPilotReport]
    let status: WeatherProductStatus

    var body: some View {
        PadSection("Pilot reports near the route") {
            ForEach(reports) { report in
                if report.id != reports.first?.id { PadDivider() }
                PadPlanReportRow(near: report)
            }
            if reports.isEmpty {
                if let failure = status.failure {
                    PadPlaceholder(kind: .failed, title: "Pilot reports could not be loaded", message: failure)
                } else if status.receipt == nil {
                    PadPlaceholder(kind: .loading, title: "Loading pilot reports")
                } else {
                    PadPlaceholder(kind: .empty, title: "None in the last hours")
                }
            }
        }
    }
}

private struct PadPlanReportRow: View {
    let near: NearbyPilotReport
    @State private var showsRaw = false

    var body: some View {
        let report = near.report
        Button { withAnimation(.snappy) { showsRaw.toggle() } } label: {
            HStack(alignment: .firstTextBaseline) {
                VStack(alignment: .leading, spacing: 2) {
                    Text(findings).font(.padBody)
                    Text(
                        [
                            report.altitudeFt.map(PadFormat.altitude), report.aircraft,
                            String(format: "%.0f NM along, %.0f NM off the route", near.alongNm, near.offsetNm),
                            PadFormat.zulu(report.observedUnix),
                        ].compactMap { $0 }.joined(separator: ", ")
                    )
                    .font(.padNote)
                    .foregroundStyle(.secondary)
                    if showsRaw {
                        Text(report.raw).font(.padCode).textSelection(.enabled).padding(.top, PadStyle.Space.small)
                    }
                }
                .multilineTextAlignment(.leading)
                Spacer(minLength: PadStyle.Space.small)
                PadDisclosure(isOpen: showsRaw)
            }
            .padRow()
        }
        .buttonStyle(.plain)
    }

    private var findings: String {
        let found = [
            near.report.turbulence.map { "Turbulence: \($0)" }, near.report.icing.map { "Icing: \($0)" },
        ].compactMap { $0 }
        return found.isEmpty ? "No turbulence or icing given" : found.joined(separator: ", ")
    }
}
