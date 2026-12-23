import FlightDeckKit
import SwiftUI

/// The latest report of the airport, and its forecast.
struct PadPointWeatherSection: View {
    let conditions: PadPointConditions
    let ident: String
    /// The forecast for the time of the flight is shown above, so the whole forecast can stay closed.
    let hasOutlook: Bool

    var body: some View {
        PadSection("Weather report") {
            if let weather = conditions.weather {
                PadPointReportAge(weather: weather, ident: ident, refreshFailed: conditions.weatherFailed)
                ForEach(Array(values(weather).enumerated()), id: \.offset) { _, field in
                    PadDivider()
                    PadReportValueRow(label: field.label, value: field.value)
                }
                PadDivider()
                PadPointRawReport(title: "Report as sent", text: weather.rawMetar)
            } else if conditions.isLoadingWeather {
                PadPlaceholder(kind: .loading, title: "Getting the report")
            } else {
                PadPlaceholder(
                    kind: .failed, title: "No report received for \(ident)",
                    message: "The airport may not report weather, or this iPad is offline."
                )
            }
        } accessory: {
            refresh
        }
        if let weather = conditions.weather {
            PadPointForecastSection(weather: weather, startsOpen: !hasOutlook)
        }
    }

    /// The category and the time stand above the values.
    private func values(_ weather: AirportWeatherSnapshot) -> [BriefingDecodedField] {
        weather.decodedMetar.fields.filter { !["Flight Category", "Observed"].contains($0.label) }
    }

    @ViewBuilder
    private var refresh: some View {
        if conditions.isLoadingWeather {
            ProgressView().controlSize(.small)
        } else {
            Button {
                Task { await conditions.refreshWeather() }
            } label: {
                Image(systemName: "arrow.clockwise")
                    .font(.padBody)
                    .frame(minWidth: PadStyle.target, minHeight: PadStyle.target)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .foregroundStyle(PadTheme.accent)
            .padding(.vertical, -PadStyle.Space.medium)
            .accessibilityLabel("Get the latest report")
        }
    }
}

/// Category and age of a report. An old one says so.
private struct PadPointReportAge: View {
    let weather: AirportWeatherSnapshot
    let ident: String
    let refreshFailed: Bool

    /// Stations report every hour, so an older report means that one is missing.
    private static let oldAfter: TimeInterval = 90 * 60

    var body: some View {
        TimelineView(.everyMinute) { context in
            VStack(alignment: .leading, spacing: PadStyle.Space.tight) {
                if let category = weather.category {
                    PadCategoryLabel(category: category)
                } else {
                    Text("Flight category not known").font(.padBody)
                }
                if let date = weather.observedAt(now: context.date) {
                    let age = "\(PadFormat.zulu(date)), \(PadFormat.age(since: date, now: context.date))"
                    if context.date.timeIntervalSince(date) > Self.oldAfter {
                        PadStatusLabel(status: .caution, text: "Old report\(station), \(age)")
                    } else {
                        Text("Reported\(station) \(age)")
                            .font(.padDetail)
                            .foregroundStyle(.secondary)
                    }
                }
                if refreshFailed { PadStatusLabel(status: .caution, text: "No newer report received") }
            }
            .padRow()
            .accessibilityElement(children: .combine)
        }
    }

    /// Named only when another airport's report stands in.
    private var station: String { weather.stationId == ident ? "" : " by \(weather.stationId)" }
}

private struct PadPointForecastSection: View {
    let weather: AirportWeatherSnapshot
    let startsOpen: Bool
    @State private var choice: Bool?

    var body: some View {
        let isOpen = choice ?? startsOpen
        PadSection {
            if let raw = weather.rawTaf, !raw.isEmpty {
                let fields = weather.decodedTaf?.fields ?? []
                Button { withAnimation(.snappy) { choice = !isOpen } } label: {
                    HStack(spacing: PadStyle.Space.medium) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text("Forecast").font(.padSection)
                            if let valid = fields.first(where: { $0.label == "Valid" })?.value {
                                Text("Valid \(valid)").font(.padNote).foregroundStyle(.secondary)
                            }
                        }
                        Spacer(minLength: PadStyle.Space.medium)
                        PadDisclosure(isOpen: isOpen)
                    }
                    .padRow()
                    .accessibilityElement(children: .combine)
                }
                .buttonStyle(.plain)
                .accessibilityValue(isOpen ? "Expanded" : "Collapsed")
                if isOpen {
                    ForEach(Array(fields.filter { $0.label != "Valid" }.enumerated()), id: \.offset) { _, field in
                        PadDivider()
                        PadReportValueRow(label: field.label, value: field.value)
                    }
                    PadDivider()
                    PadPointRawReport(title: "Forecast as sent", text: raw)
                }
            } else {
                PadPlaceholder(kind: .empty, title: "No forecast for this airport")
            }
        }
    }
}

/// The original text, for checking what was decoded.
private struct PadPointRawReport: View {
    let title: String
    let text: String
    @State private var isOpen = false

    var body: some View {
        Button { withAnimation(.snappy) { isOpen.toggle() } } label: {
            HStack {
                Text(title).font(.padBody)
                Spacer(minLength: PadStyle.Space.medium)
                PadDisclosure(isOpen: isOpen)
            }
            .padRow()
        }
        .buttonStyle(.plain)
        .accessibilityValue(isOpen ? "Expanded" : "Collapsed")
        if isOpen {
            Text(text)
                .font(.padCode)
                .textSelection(.enabled)
                .padding(.horizontal, PadStyle.Space.large)
                .padding(.bottom, PadStyle.Space.medium)
        }
    }
}
