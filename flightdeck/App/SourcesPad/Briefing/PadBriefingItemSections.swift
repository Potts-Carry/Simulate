import FlightDeckKit
import SwiftUI

/// What is left to use at the departure or destination airport.
struct PadBriefingRunwaysSection: View {
    let runways: BriefingRunwayAdequacy

    var body: some View {
        PadSection("Runways at \(runways.airport)", note: note) {
            switch runways.meetsRequiredLength {
            case false?:
                PadStatusLabel(status: .stop, text: "No open runway fits your aircraft\(missingUse)").padRow()
                PadDivider()
            case true?:
                PadStatusLabel(status: .good, text: "Long enough for your aircraft").padRow()
                PadDivider()
            case nil: EmptyView()
            }
            PadValueRow(label: "Open", value: "\(runways.openRunwayCount) of \(runways.openRunwayCount + runways.closedRunwayCount)")
            if !runways.closedRunwayLabels.isEmpty {
                PadDivider()
                PadValueRow(label: "Closed", value: words(runways.closedRunwayLabels))
            }
            if !runways.restrictions.isEmpty {
                PadDivider()
                PadValueRow(label: "Limits", value: words(runways.restrictions))
            }
            PadDivider()
            if let takeoff = runways.longestTakeoffFt, takeoff == runways.longestLandingFt {
                PadValueRow(label: "Longest", value: BriefingRunwayAdequacy.length(takeoff))
            } else {
                PadValueRow(label: "Longest for takeoff", value: BriefingRunwayAdequacy.length(runways.longestTakeoffFt))
                PadDivider()
                PadValueRow(label: "Longest for landing", value: BriefingRunwayAdequacy.length(runways.longestLandingFt))
            }
        }
    }

    /// Set when only one of takeoff and landing is the problem.
    private var missingUse: String {
        switch (runways.meetsTakeoffLength, runways.meetsLandingLength) {
        case (false?, false?): ""
        case (false?, _): " for takeoff"
        case (_, false?): " for landing"
        default: ""
        }
    }

    private var note: String? {
        runways.meetsRequiredLength == nil ? "Not compared with the length your aircraft needs." : nil
    }

    private func words(_ labels: [String]) -> String {
        labels.map(BriefingRunwayAdequacy.words).joined(separator: "\n")
    }
}

/// Decoded values of a weather report, or periods of a forecast.
struct PadBriefingReportSection: View {
    let entry: PadBriefingEntry

    var body: some View {
        let values = entry.reportValues
        if !values.isEmpty {
            PadSection(entry.item.category == .taf ? "Forecast" : "Observation") {
                ForEach(Array(values.enumerated()), id: \.offset) { index, field in
                    if index > 0 { PadDivider() }
                    // A forecast period is a sentence and needs the whole width.
                    ViewThatFits(in: .horizontal) {
                        HStack(spacing: PadStyle.Space.medium) {
                            Text(field.label).font(.padBody)
                            Spacer(minLength: PadStyle.Space.medium)
                            Text(field.value).font(.padValue).foregroundStyle(.secondary)
                        }
                        .lineLimit(1)
                        VStack(alignment: .leading, spacing: 2) {
                            Text(field.label).font(.padBody)
                            Text(field.value).font(.padValue).foregroundStyle(.secondary)
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                    }
                    .padRow()
                    .accessibilityElement(children: .combine)
                }
            }
        }
    }
}
