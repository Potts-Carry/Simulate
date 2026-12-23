import FlightDeckKit
import SwiftUI

/// The next step as the prominent button, the others beside it, and why one is not possible.
struct PadFilingActionButtons: View {
    let model: PadFilingModel
    let state: FlightPlanFormState

    private var main: PadFilingAction? { .main(for: state.record) }
    private var isSignedOut: Bool { state.authBlockedReason != nil }

    /// A briefing is about the route on the map, which another saved plan need not match.
    private var others: [PadFilingAction] {
        let usual = PadFilingAction.others(for: state.record)
        let enabled = PadFilingAction.allCases.filter {
            $0 != .amend && $0 != main && model.capability(of: $0)?.enabled == true
        }
        return PadFilingAction.allCases.filter {
            (usual.contains($0) || enabled.contains($0)) && ($0 != .brief || model.isAuthoritative)
        }
    }

    var body: some View {
        if main != nil || !others.isEmpty {
            VStack(alignment: .leading, spacing: PadStyle.Space.medium) {
                ViewThatFits(in: .horizontal) {
                    HStack(spacing: PadStyle.Space.medium) { buttons }
                    VStack(spacing: PadStyle.Space.small) { buttons }
                }
                .controlSize(.large)
                ForEach(blockers, id: \.action) { blocker in
                    PadStatusLabel(status: .note, text: blocker.text)
                }
            }
            .padRow()
        }
    }

    @ViewBuilder
    private var buttons: some View {
        // Without an account the other steps only lead to what is still missing.
        if isSignedOut, model.controller.isOidcFilingConfigured {
            Button { model.presented = .account } label: {
                Text("Sign in").fixedSize().frame(maxWidth: .infinity)
            }
            .padButton(isFirst: true)
        }
        if let main {
            button(main).padButton(isFirst: !isSignedOut)
        }
        ForEach(others) { button($0).padButton(isFirst: false) }
    }

    private func button(_ action: PadFilingAction) -> some View {
        Button(role: action == .cancel ? .destructive : nil) {
            model.perform(action)
        } label: {
            HStack(spacing: PadStyle.Space.small) {
                if isBusy(action) { ProgressView() }
                Text(action.title)
            }
            .fixedSize(horizontal: true, vertical: false)
            .frame(maxWidth: .infinity)
        }
        .disabled(model.blocker(of: action) != nil || model.work != nil)
    }

    private func isBusy(_ action: PadFilingAction) -> Bool {
        switch model.work {
        case .brief: action == .brief
        case .transmit: action == main
        case .sync, nil: false
        }
    }

    private var blockers: [(action: PadFilingAction, text: String)] {
        ([main].compactMap { $0 } + others).compactMap { action in
            model.blocker(of: action).map { (action, "\(action.title): \($0)") }
        }
    }
}
