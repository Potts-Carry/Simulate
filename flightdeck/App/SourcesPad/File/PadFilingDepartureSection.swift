import FlightDeckKit
import SwiftUI

/// Where and when the flight starts: Item 13.
struct PadFilingDepartureSection: View {
    let model: PadFilingModel
    let state: FlightPlanFormState
    let focus: FocusState<PadFilingField?>.Binding

    private static let quickTimes = [
        ("In 15 minutes", 15), ("In 30 minutes", 30), ("In 1 hour", 60), ("In 2 hours", 120), ("In 24 hours", 1440),
    ]

    var body: some View {
        PadSection("Departure") {
            PadFilingGroupProblems(model: model, group: .departure)
            PadFilingTextRow(
                model: model, field: .departure, focus: focus,
                detail: PadFilingPlaceName.of(state.record.plan.departure, controller: model.controller)
            )
            if state.requiresDepField18 {
                PadDivider()
                PadFilingTextRow(model: model, field: .entry(.dep), focus: focus)
            }
            PadDivider()
            PadFilingRow(model: model, place: .departureTime) { time }
            PadDivider()
            zoneRow
        } accessory: {
            TimelineView(.everyMinute) { context in
                Text("Now \(PadFormat.zulu(context.date))")
                    .font(.padDetail)
                    .foregroundStyle(.secondary)
            }
        }
    }

    @ViewBuilder
    private var time: some View {
        if let date = model.departureDate {
            PadControlRow(label: "Time", detail: detail(of: date)) {
                HStack(spacing: PadStyle.Space.small) {
                    DatePicker(
                        "Departure time, \(model.zone.name)", selection: departure,
                        displayedComponents: [.date, .hourAndMinute]
                    )
                    .labelsHidden()
                    .environment(\.timeZone, model.zone.timeZone)
                    .environment(\.locale, model.zone.isUtc ? PadFilingClock.locale : .autoupdatingCurrent)
                    quickMenu("Set from now", symbol: "clock.arrow.circlepath")
                }
            }
        } else {
            PadControlRow(label: "Time", detail: "Not set") {
                quickMenu("Set time", symbol: nil)
            }
        }
    }

    private func quickMenu(_ title: String, symbol: String?) -> some View {
        Menu {
            ForEach(Self.quickTimes, id: \.1) { name, minutes in
                Button(name) { model.setDeparture(minutesFromNow: minutes) }
            }
        } label: {
            Group {
                if let symbol {
                    Image(systemName: symbol)
                } else {
                    Text(title).font(.padBody)
                }
            }
            .frame(minWidth: PadStyle.target, minHeight: PadStyle.target)
        }
        .tint(PadTheme.accent)
        .accessibilityLabel(title)
    }

    private var zoneRow: some View {
        PadMenuRow(label: "Entered in", selection: zone) {
            let date = model.departureDate ?? Date()
            if let airport = model.departureAirportZone, airport.identifier != model.zone.identifier {
                Section {
                    Text("\(airport.name) (\(airport.offset(at: date)))").tag(airport)
                }
            }
            Section {
                ForEach(PadFilingZone.choices(including: model.zone)) { zone in
                    Text(zone.isUtc ? zone.name : "\(zone.name) (\(zone.offset(at: date)))").tag(zone)
                }
            }
        }
    }

    /// The time ATC uses, unless that is what the row already shows.
    private func detail(of date: Date) -> String? {
        model.zone.isUtc ? nil : PadFormat.zuluDay(date)
    }

    private var departure: Binding<Date> {
        Binding { model.departureDate ?? Date() } set: { model.setDeparture($0) }
    }

    private var zone: Binding<PadFilingZone> {
        Binding { model.zone } set: { model.use($0) }
    }
}
