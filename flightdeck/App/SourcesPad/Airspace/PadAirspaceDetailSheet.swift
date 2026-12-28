import FlightDeckKit
import SwiftUI

/// One airspace: whether it matters now, between which altitudes, and whom to call.
struct PadAirspaceDetailSheet: View {
    let airspace: InspectedAirspace
    var embeddedInParentStack = false
    let onFocusOnMap: (InspectedAirspace) -> Void

    @Environment(\.dismiss) private var dismiss

    var body: some View {
        Group {
            if embeddedInParentStack {
                content
            } else {
                NavigationStack {
                    content.toolbar {
                        ToolbarItem(placement: .confirmationAction) { Button("Done") { dismiss() } }
                    }
                }
            }
        }
        .tint(PadTheme.accent)
        .preferredColorScheme(.dark)
    }

    private var content: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: PadStyle.Space.section) {
                summary
                if !airspace.isFlightRestriction { frequencies }
                if !airspace.remarkLines.isEmpty { PadAirspaceRemarks(airspace: airspace) }
                if let table = airspace.cruiseTable, !table.bands.isEmpty { PadAirspaceCruiseLevels(table: table) }
            }
            .padding(PadStyle.Space.large)
        }
        .background(PadTheme.background)
        .navigationTitle(airspace.ident.isEmpty ? "Airspace" : airspace.ident)
        .navigationBarTitleDisplayMode(.inline)
    }

    private var summary: some View {
        PadSection {
            VStack(alignment: .leading, spacing: 2) {
                Text(airspace.name).font(.padTitle)
                Text(airspace.kindTitle).font(.padDetail).foregroundStyle(.secondary)
                if let state = airspace.restrictionState {
                    PadStatusLabel(status: state.status, text: state.text)
                }
            }
            .fixedSize(horizontal: false, vertical: true)
            .padRow()
            .accessibilityElement(children: .combine)
            .accessibilityAddTraits(.isHeader)
            PadDivider()
            PadReportValueRow(label: "Altitudes", value: airspace.altitudeSummary)
            if let hours = airspace.hoursInWords {
                PadDivider()
                PadReportValueRow(label: "Hours", value: hours)
            }
            if !airspace.agency.isEmpty {
                PadDivider()
                PadReportValueRow(label: airspace.isFlightRestriction ? "Issued by" : "Controlled by", value: airspace.agency)
            }
            PadDivider()
            PadActionRow(title: "Show on the map") { onFocusOnMap(airspace) }
        }
    }

    private var frequencies: some View {
        PadSection("Frequencies", note: missingControl) {
            if airspace.frequencies.isEmpty {
                PadPlaceholder(
                    kind: .empty, title: "No frequency known for this airspace",
                    message: "Look on the chart, or ask the controller you are talking to."
                )
            } else {
                PadFrequencyRows(frequencies: airspace.frequencies)
            }
        }
    }
}

extension PadAirspaceDetailSheet {
    /// Said when frequencies are listed but none of them is the one to call before entering.
    private var missingControl: String? {
        guard !airspace.frequencies.isEmpty, airspace.controlFrequency == nil,
              ["B", "C", "D"].contains(airspace.classCode.uppercased()) else { return nil }
        let whom = airspace.classCode.uppercased() == "D" ? "tower" : "approach"
        return "The \(whom) frequency is not in this data. Look on the VFR chart."
    }
}

/// What the publisher says about the airspace. The number of a restriction opens its original.
private struct PadAirspaceRemarks: View {
    let airspace: InspectedAirspace

    var body: some View {
        PadSection("Remarks") {
            ForEach(Array(airspace.remarkLines.enumerated()), id: \.offset) { index, line in
                if index > 0 { PadDivider() }
                if let original = original(of: line) {
                    Link(destination: original) {
                        HStack {
                            Text(line).font(.padBody).multilineTextAlignment(.leading)
                            Spacer(minLength: PadStyle.Space.medium)
                            Image(systemName: "arrow.up.right").font(.footnote).accessibilityHidden(true)
                        }
                        .padRow()
                    }
                    .foregroundStyle(PadTheme.accent)
                    .accessibilityHint("Opens the original on the FAA website")
                } else {
                    Text(line)
                        .font(.padBody)
                        .fixedSize(horizontal: false, vertical: true)
                        .textSelection(.enabled)
                        .padRow()
                }
            }
        }
    }

    private func original(of line: String) -> URL? {
        guard airspace.isFlightRestriction, line.hasPrefix("FDC "),
              let number = line.split(separator: " ").dropFirst().first else { return nil }
        let page = number.replacingOccurrences(of: "/", with: "_")
        return URL(string: "https://tfr.faa.gov/tfr3/?page=detail_\(page)")
    }
}

/// Cruising altitudes by direction of flight.
private struct PadAirspaceCruiseLevels: View {
    let table: AirspaceCruiseTable

    var body: some View {
        PadSection("Cruising altitudes", note: table.courseBasis.isEmpty ? nil : table.courseBasis) {
            ForEach(Array(table.bands.enumerated()), id: \.offset) { index, band in
                if index > 0 { PadDivider() }
                VStack(alignment: .leading, spacing: PadStyle.Space.tight) {
                    Text(band.stratum).font(.padBody.weight(.semibold))
                    course("Courses 000° to 179°", band.eastbound)
                    course("Courses 180° to 359°", band.westbound)
                }
                .fixedSize(horizontal: false, vertical: true)
                .padRow()
                .accessibilityElement(children: .combine)
            }
        }
    }

    private func course(_ label: String, _ levels: String) -> some View {
        ViewThatFits(in: .horizontal) {
            HStack(alignment: .firstTextBaseline, spacing: PadStyle.Space.medium) {
                Text(label).foregroundStyle(.secondary)
                Spacer(minLength: PadStyle.Space.medium)
                Text(levels)
            }
            .lineLimit(1)
            VStack(alignment: .leading, spacing: 0) {
                Text(label).foregroundStyle(.secondary)
                Text(levels)
            }
        }
        .font(.padDetail)
    }
}
