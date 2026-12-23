import FlightDeckKit
import SwiftUI

/// Rules, kind of flight and aircraft: Items 7 to 10.
struct PadFilingFlightSection: View {
    let model: PadFilingModel
    let state: FlightPlanFormState
    let focus: FocusState<PadFilingField?>.Binding

    private var plan: IcaoFlightPlan { state.record.plan }

    var body: some View {
        PadSection("Flight") {
            PadFilingGroupProblems(model: model, group: .flight)
            rules
            PadDivider()
            PadFilingRow(model: model, place: .flightType) {
                PadMenuRow(label: "Kind of flight", selection: flightType) {
                    Text("Not stated").tag(FlightType?.none)
                    ForEach(FlightType.allCases, id: \.self) { Text($0.words).tag(FlightType?.some($0)) }
                }
            }
            PadDivider()
            PadFilingIdentityRows(model: model, state: state, focus: focus)
            PadDivider()
            PadFilingTextRow(model: model, field: .aircraftType, focus: focus)
            if state.requiresTypField18 {
                PadDivider()
                PadFilingTextRow(model: model, field: .entry(.typ), focus: focus)
            }
            PadDivider()
            PadFilingRow(model: model, place: .wake) {
                PadMenuRow(label: "Wake turbulence", selection: wake) {
                    ForEach(WakeTurbulenceCategory.allCases, id: \.self) { Text($0.words).tag($0) }
                }
            }
            PadDivider()
            PadFilingRow(model: model, place: .aircraftCount) {
                PadAdjustRow(label: "Aircraft in the flight", value: "\(plan.aircraftCount)") { step in
                    let count = min(max(Int(plan.aircraftCount) + step, 1), 99)
                    model.send(.setAircraftCount(UInt8(count)), touching: .aircraftCount)
                }
            }
            PadDivider()
            equipment
        }
    }

    private var rules: some View {
        PadFilingRow(model: model, place: .rules) {
            PadControlRow(
                label: "Flight rules", detail: state.canEditFlightRules ? nil : "Fixed after filing"
            ) {
                Picker("Flight rules", selection: rulesBinding) {
                    ForEach(FlightRules.allCases, id: \.self) { Text($0.rawValue).tag($0) }
                }
                .pickerStyle(.segmented)
                .frame(maxWidth: 200)
                .disabled(!state.canEditFlightRules)
            }
        }
    }

    @ViewBuilder
    private var equipment: some View {
        PadFilingRow(model: model, place: .equipment) {
            Button { model.presented = .aircraft } label: {
                PadValueRow(
                    label: "Equipment", value: "\(state.encoded10a) / \(state.encoded10b)",
                    detail: "Radios, navigation and transponder, as saved with the aircraft", opens: true
                )
            }
            .buttonStyle(.plain)
            .accessibilityHint("Opens the aircraft")
        }
        if let offer = model.equipmentOffer {
            PadDivider()
            PadActionRow(
                title: "Use the equipment of \(offer.aircraft)", detail: offer.encoded,
                action: model.acceptEquipmentOffer
            )
        }
    }

    private var rulesBinding: Binding<FlightRules> {
        Binding { plan.flightRules } set: { model.send(.setFlightRules($0), touching: .rules) }
    }

    private var flightType: Binding<FlightType?> {
        Binding { plan.flightType } set: { model.send(.setFlightType($0), touching: .flightType) }
    }

    private var wake: Binding<WakeTurbulenceCategory> {
        Binding { plan.wakeTurbulence } set: { model.send(.setWakeTurbulence($0), touching: .wake) }
    }
}
