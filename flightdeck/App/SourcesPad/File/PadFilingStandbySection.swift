import FlightDeckKit
import SwiftUI
import UIKit

/// The route in reserve: an amendment from ATC, a diversion, or another way to the destination.
struct PadFilingStandbySection: View {
    let model: PadFilingModel
    let state: FlightPlanFormState
    let focus: FocusState<PadFilingField?>.Binding

    @State private var confirmsDiscard = false
    @State private var pasteProblem: String?

    private static let fields: [PadFilingField] = [
        .standbyDeparture, .standbyRoute, .standbySpeed, .standbyLevel, .standbyDestination, .standbyTotalEet,
    ]

    var body: some View {
        PadFilingClosableSection(model: model, group: .standby, title: title, summary: summary) {
            if let standby = state.record.standby {
                contents(of: standby)
            } else {
                PadActionRow(title: "Copy the active route", action: model.copyToStandby)
                PadDivider()
                pasteRow
            }
        }
        .alert("No amendment to paste", isPresented: hasPasteProblem) {
            Button("OK", role: .cancel) {}
        } message: {
            Text(pasteProblem ?? "")
        }
    }

    private var title: String {
        state.record.standby?.source == .atcAmendment ? "ATC amendment, in standby" : "Standby route"
    }

    private var summary: String {
        guard let standby = state.record.standby else { return "None" }
        let ends = [standby.plan.departure, standby.plan.destination].map { $0?.icaoString ?? "?" }
        return ends.joined(separator: " → ") + (standby.plan.routeRaw.isEmpty ? "" : " via \(standby.plan.routeRaw)")
    }

    @ViewBuilder
    private func contents(of standby: StandbyPlanSlot) -> some View {
        PadFilingRow(model: model, place: .head(.standby)) {
            VStack(alignment: .leading, spacing: PadStyle.Space.tight) {
                Text(state.standbyDiffSummary.isEmpty ? "Same as the active route" : "Changes from the active route")
                    .font(.padBody)
                ForEach(Array(state.standbyDiffSummary.enumerated()), id: \.offset) { _, line in
                    Text(line).font(.padDetail).foregroundStyle(.secondary)
                }
                if let note = standby.note, !note.isEmpty {
                    Text(note).font(.padNote).foregroundStyle(.secondary)
                }
            }
            .padRow()
            .accessibilityElement(children: .combine)
        }
        PadDivider()
        ForEach(Self.fields, id: \.self) { field in
            PadFilingTextRow(model: model, field: field, focus: focus)
            if field == .standbyRoute { PadFilingUnknownPoints(model: model, slot: .standby) }
            PadDivider()
        }
        buttons
        PadDivider()
        pasteRow
    }

    private var buttons: some View {
        ViewThatFits(in: .horizontal) {
            HStack(spacing: PadStyle.Space.medium) { choices }
            VStack(spacing: PadStyle.Space.small) { choices }
        }
        .controlSize(.large)
        .padRow()
        .alert("Discard the standby route?", isPresented: $confirmsDiscard) {
            Button("Discard", role: .destructive) { model.discardStandby() }
            Button("Cancel", role: .cancel) {}
        }
    }

    @ViewBuilder
    private var choices: some View {
        Button(action: model.activateStandby) { Text("Activate").frame(maxWidth: .infinity) }
            .buttonStyle(.borderedProminent)
        Button(action: model.swapStandby) { Text("Swap with active").frame(maxWidth: .infinity) }
            .buttonStyle(.bordered)
        Button(role: .destructive) { confirmsDiscard = true } label: { Text("Discard").frame(maxWidth: .infinity) }
            .buttonStyle(.bordered)
    }

    private var hasPasteProblem: Binding<Bool> {
        Binding { pasteProblem != nil } set: { if !$0 { pasteProblem = nil } }
    }

    private var pasteRow: some View {
        PadActionRow(
            title: "Paste an ATC amendment",
            detail: state.record.standby == nil ? nil : "Replaces the standby route"
        ) {
            pasteProblem = model.stageAmendment(UIPasteboard.general.string ?? "")
        }
    }
}
