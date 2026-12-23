import FlightDeckKit
import SwiftUI

/// Weather at one airport: what is reported now and what is forecast for when the flight is there.
struct PadPlanAirportWeather: View {
    let role: String
    let outlook: AirportOutlook
    var daylight: Daylight?

    var body: some View {
        PadSection("\(role), \(outlook.ident)") {
            if let observed = outlook.observed {
                PadPlanObservedRows(observed: observed, isElsewhere: observed.station != outlook.ident)
            } else {
                PadPlaceholder(kind: .empty, title: "No report within 30 NM")
            }
            PadDivider()
            if let forecast = outlook.forecast {
                PadPlanForecastRows(forecast: forecast, isElsewhere: forecast.station != outlook.ident)
            } else {
                PadPlaceholder(kind: .empty, title: "No forecast for this time within 40 NM")
            }
            if let density = outlook.densityAltitudeFt {
                PadDivider()
                PadValueRow(label: "Density altitude", value: PadFormat.nearest(100, density))
            }
            if let daylight, let light = Self.light(daylight) {
                PadDivider()
                PadValueRow(label: light.label, value: light.value, status: daylight.isNight ? .note : nil)
            }
        } accessory: {
            Text(PadFormat.zulu(outlook.atUnix)).font(.padDetail).foregroundStyle(.secondary)
        }
    }

    private static func light(_ daylight: Daylight) -> (label: String, value: String)? {
        if daylight.isNight, let dawn = daylight.civilDawnUnix, let dusk = daylight.civilDuskUnix {
            return ("Night arrival", "Dusk \(PadFormat.zulu(dusk)), dawn \(PadFormat.zulu(dawn))")
        }
        return daylight.sunsetUnix.map { ("Sunset", "\(PadFormat.zulu($0)), \(PadFormat.local($0))") }
    }
}

private struct PadPlanObservedRows: View {
    let observed: AirportOutlook.Observed
    let isElsewhere: Bool

    var body: some View {
        PadPlanConditionsRow(
            title: "Now", category: observed.category, conditions: observed.conditions,
            source: [
                isElsewhere ? "\(observed.station), \(String(format: "%.0f NM", observed.distanceNm)) away" : nil,
                "reported \(PadFormat.zulu(observed.observedUnix))",
                observed.temperatureC.map { "temperature \(PadFormat.temperature($0))" },
                observed.dewpointC.map { "dewpoint \(PadFormat.temperature($0))" },
                observed.altimeterInHg.map { String(format: "altimeter %.2f", $0) },
            ].compactMap { $0 }.joined(separator: ", "),
            raw: observed.raw
        )
    }
}

private struct PadPlanForecastRows: View {
    let forecast: AirportOutlook.Forecast
    let isElsewhere: Bool

    var body: some View {
        PadPlanConditionsRow(
            title: "At \(PadFormat.zulu(forecast.expectedAtUnix))", category: forecast.expected.category,
            conditions: forecast.expected.prevailing,
            source: [
                isElsewhere ? "\(forecast.station), \(String(format: "%.0f NM", forecast.distanceNm)) away" : nil,
                forecast.issuedUnix.map { "forecast made \(PadFormat.zulu($0))" },
            ].compactMap { $0 }.joined(separator: ", "),
            raw: forecast.raw
        )
        ForEach(Array(forecast.expected.variations.enumerated()), id: \.offset) { _, variation in
            HStack(alignment: .firstTextBaseline, spacing: PadStyle.Space.medium) {
                PadCategoryLabel(category: variation.category).frame(width: 72, alignment: .leading)
                Text("\(Self.chance(of: variation)): \(PadPlanConditionsRow.words(for: variation.conditions))")
                    .font(.padDetail)
                    .foregroundStyle(.secondary)
            }
            .padding(.horizontal, PadStyle.Space.large)
            .padding(.bottom, PadStyle.Space.medium)
            .accessibilityElement(children: .combine)
        }
    }

    private static func chance(of variation: AirportOutlook.Variation) -> String {
        let chance = variation.probabilityPct.map { "\($0) % chance" }
        switch variation.kind {
        case .prevailing: return "Expected"
        case .becoming: return "Changing to"
        case .temporary: return chance.map { "\($0), at times" } ?? "At times"
        case .probable: return chance ?? "Possible"
        }
    }
}

/// Category and conditions in words. A tap shows the report as it was sent.
struct PadPlanConditionsRow: View {
    let title: String
    let category: WeatherCategory?
    let conditions: StationConditions
    let source: String
    let raw: String
    @State private var showsRaw = false

    var body: some View {
        Button { withAnimation(.snappy) { showsRaw.toggle() } } label: {
            HStack(alignment: .firstTextBaseline, spacing: PadStyle.Space.medium) {
                PadCategoryLabel(category: category).frame(width: 72, alignment: .leading)
                VStack(alignment: .leading, spacing: 2) {
                    Text(title).font(.padBody.weight(.semibold))
                    Text(Self.words(for: conditions)).font(.padBody)
                    if !source.isEmpty {
                        Text(source.prefix(1).uppercased() + source.dropFirst())
                            .font(.padNote)
                            .foregroundStyle(.secondary)
                    }
                    if showsRaw {
                        Text(raw).font(.padCode).textSelection(.enabled).padding(.top, PadStyle.Space.small)
                    }
                }
                .multilineTextAlignment(.leading)
                Spacer(minLength: PadStyle.Space.small)
                PadDisclosure(isOpen: showsRaw)
            }
            .padRow()
        }
        .buttonStyle(.plain)
        .accessibilityHint(showsRaw ? "Hides the original report" : "Shows the original report")
    }

    static func words(for conditions: StationConditions) -> String {
        [
            "Wind \(PadFormat.wind(conditions).lowercasedFirst)",
            "visibility \(PadFormat.visibility(conditions).lowercasedFirst)",
            "ceiling \(PadFormat.ceiling(conditions).lowercasedFirst)",
            conditions.weather,
        ].compactMap { $0 }.joined(separator: ", ")
    }
}

private extension String {
    var lowercasedFirst: String { prefix(1).lowercased() + dropFirst() }
}
