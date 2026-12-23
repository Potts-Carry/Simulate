import FlightDeckKit
import SwiftUI

/// The departure clearance: whether it can be had by data, what ATC said, and how to get it by
/// voice.
struct PadClearanceSection: View {
    let model: PadClearanceModel
    let form: PadFilingModel

    @State private var confirmsReplace = false

    var body: some View {
        if form.filedMeta == nil {
            PadFilingClosableSection(
                model: form, group: .clearance, title: "Clearance", summary: model.desk?.headline ?? "Not available"
            ) { content }
        } else {
            PadSection("Clearance") { content }
        }
    }

    @ViewBuilder
    private var content: some View {
        if let desk = model.desk {
            state(of: desk)
            if let clearance = desk.clearance {
                PadDivider()
                PadClearanceRows(clearance: clearance, desk: desk)
            }
            messages(desk)
            buttons(desk)
            PadDivider()
            voice(desk)
        } else {
            PadPlaceholder(
                kind: .failed, title: "Clearance not available", message: "Contact clearance delivery by voice."
            )
        }
        #if FLIGHTDECK_STAGING
        PadDivider()
        PadClearanceSimulationRow(model: model)
        #endif
    }

    private func state(of desk: ClearanceDeskState) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: PadStyle.Space.medium) {
            if model.isWaiting {
                ProgressView()
            } else {
                Image(systemName: desk.phase.status.symbol)
                    .foregroundStyle(desk.phase.status.tint)
                    .accessibilityLabel(desk.phase.status.spoken)
            }
            PadRowLabel(text: desk.headline, detail: desk.detail)
        }
        .padRow()
        .accessibilityElement(children: .combine)
    }

    @ViewBuilder
    private func messages(_ desk: ClearanceDeskState) -> some View {
        let problems = [desk.planChangeWarning, desk.rejection?.message, model.failure].compactMap { $0 }
        ForEach(Array(problems.enumerated()), id: \.offset) { _, text in
            PadDivider()
            PadStatusLabel(status: .caution, text: text).padRow()
        }
    }

    // MARK: Actions

    @ViewBuilder
    private func buttons(_ desk: ClearanceDeskState) -> some View {
        let offersRequest = desk.request.enabled || desk.phase.offersRequest
        if offersRequest || desk.acknowledge.enabled || desk.loadStandby.enabled {
            PadDivider()
            ViewThatFits(in: .horizontal) {
                HStack(spacing: PadStyle.Space.medium) { choices(desk, offersRequest: offersRequest) }
                VStack(spacing: PadStyle.Space.small) { choices(desk, offersRequest: offersRequest) }
            }
            .controlSize(.large)
            .padRow()
            .alert(
                "Replace the standby route?", isPresented: $confirmsReplace
            ) {
                Button("Replace with the clearance", role: .destructive, action: load)
                Button("Cancel", role: .cancel) {}
            } message: {
                Text("The standby route has another plan in it.")
            }
            if offersRequest, !desk.request.enabled, let reason = desk.request.disabledReason {
                PadStatusLabel(status: .note, text: reason)
                    .padding(.horizontal, PadStyle.Space.large)
                    .padding(.bottom, PadStyle.Space.medium)
            }
        }
    }

    @ViewBuilder
    private func choices(_ desk: ClearanceDeskState, offersRequest: Bool) -> some View {
        if desk.acknowledge.enabled {
            Button(action: model.accept) {
                HStack(spacing: PadStyle.Space.small) {
                    if model.isAccepting { ProgressView() }
                    Text(desk.isSimulated ? "Accept (simulated)" : "Accept")
                }
                .frame(maxWidth: .infinity)
            }
            .buttonStyle(.borderedProminent)
            .disabled(model.isAccepting)
        }
        if desk.loadStandby.enabled {
            // Accepting comes first, so only one button at a time asks to be pressed.
            loadButton.padButton(isFirst: !desk.acknowledge.enabled)
        }
        if offersRequest {
            Button(action: model.request) { Text("Request clearance").frame(maxWidth: .infinity) }
                .buttonStyle(.bordered)
                .disabled(!desk.request.enabled || model.isWaiting)
        }
    }

    private var loadButton: some View {
        Button {
            if form.record?.standby == nil { load() } else { confirmsReplace = true }
        } label: {
            Text("Load to standby").frame(maxWidth: .infinity)
        }
    }

    private func load() {
        form.finishAll()
        guard let record = form.record, let loaded = model.loadedIntoStandby(record) else { return }
        do {
            try form.commit(loaded, undoable: true)
            form.showStandby()
        } catch {
            form.failure = "The clearance was not saved with the plan: \(error.localizedDescription)"
        }
    }

    // MARK: Voice

    private func voice(_ desk: ClearanceDeskState) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: PadStyle.Space.medium) {
            Image(systemName: "headphones").foregroundStyle(.secondary).accessibilityHidden(true)
            PadRowLabel(text: "By voice", detail: desk.voice.instruction)
        }
        .padRow()
        .accessibilityElement(children: .combine)
    }
}
