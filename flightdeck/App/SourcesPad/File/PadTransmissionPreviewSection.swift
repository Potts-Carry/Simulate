#if FLIGHTDECK_STAGING
import FlightDeckKit
import SwiftUI

/// Shows what an action would send to Flight Service. Staging builds only; sends nothing.
struct PadTransmissionPreviewSection: View {
    /// What the preview depends on. It is computed again when this changes.
    private struct Subject: Equatable {
        let action: PadFilingAction
        let state: FlightPlanFormState
        let landingPlace: String
        let activationUnix: Int64
    }

    let model: PadFilingModel
    let state: FlightPlanFormState

    @State private var isOpen = false
    @State private var chosen: PadFilingAction?
    @State private var result: Result<TransmissionPreview, PadTransmissionPreviewFailure>?

    private static let notice = "Staging only. Nothing here has been sent."

    /// A briefing goes to another service and is not previewed.
    private static let actions = PadFilingAction.allCases.filter { $0 != .brief }

    private var action: PadFilingAction {
        if let chosen { return chosen }
        if model.filedMeta != nil, state.hasUnfiledLocalChanges { return .amend }
        return PadFilingAction.main(for: state.record) ?? .amend
    }

    var body: some View {
        PadClosableCard(
            title: "Transmission preview", isOpen: isOpen, spokenSummary: Self.notice, toggle: { isOpen.toggle() }
        ) {
            // Stays while the card is open, so that nobody takes the message for one that was sent.
            Text(Self.notice).font(.padDetail).foregroundStyle(.secondary)
        } content: {
            // One view, so that one task computes the preview.
            VStack(alignment: .leading, spacing: 0) { contents }
                .task(id: subject) { await compute(subject) }
        }
    }

    @ViewBuilder
    private var contents: some View {
        PadMenuRow(label: "If you were to", selection: Binding { action } set: { chosen = $0 }) {
            ForEach(Self.actions) { Text($0.title).tag($0) }
        }
        PadDivider()
        switch result {
        case nil: PadPlaceholder(kind: .loading, title: "Preparing the message")
        case let .failure(failure)?:
            PadPlaceholder(kind: .failed, title: "No preview", message: failure.message)
        case let .success(preview)?: PadTransmissionPreviewRows(preview: preview)
        }
    }

    // MARK: Computing

    private var subject: Subject {
        Subject(
            action: action, state: state, landingPlace: model.text(of: .landingPlace),
            activationUnix: Int64(model.activationTime.timeIntervalSince1970)
        )
    }

    /// The form stores text a moment after typing stops, and the wait here gathers several stored
    /// changes into one computation, away from the main thread.
    private func compute(_ subject: Subject) async {
        guard (try? await Task.sleep(for: .milliseconds(250))) != nil else { return }
        let command = Self.command(for: subject)
        let gate = subject.state.authGate
        let geometry = model.controller.routeGeometry(of: subject.state.record)
        let computed = await Task.detached(priority: .userInitiated) {
            Result { try PadTransmissionPreviewSource.preview(of: command, authGate: gate, geometry: geometry) }
                .mapError { PadTransmissionPreviewFailure(message: $0.localizedDescription) }
        }.value
        guard !Task.isCancelled else { return }
        result = computed
    }

    private static func command(for subject: Subject) -> FilingCommand {
        let record = subject.state.record
        return switch subject.action {
        case .file, .brief: .file(record: record)
        case .amend: .amend(record: record, proposedPlan: record.plan)
        case .activate: .activate(record: record, departureUtcUnix: subject.activationUnix)
        case .cancel: .cancel(record: record)
        case .close:
            .close(record: record, arrivalLocation: subject.landingPlace.isEmpty ? nil : subject.landingPlace)
        }
    }
}
#endif
