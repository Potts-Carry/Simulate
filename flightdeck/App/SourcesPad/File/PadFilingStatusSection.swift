import FlightDeckKit
import SwiftUI

/// Where the plan stands with Flight Service, and the step that comes next.
struct PadFilingStatusSection: View {
    @Bindable var model: PadFilingModel
    let state: FlightPlanFormState
    let focus: FocusState<PadFilingField?>.Binding

    private var words: PadFilingStatusWords { PadFilingStatusWords(state) }

    var body: some View {
        PadSection {
            headline
            PadDivider()
            problemRow
            signIn
            activationTime
            if model.filedMeta?.status == .overdue {
                PadFilingTextRow(model: model, field: .landingPlace, focus: focus)
                PadDivider()
            }
            PadFilingActionButtons(model: model, state: state)
            result
            if let meta = model.filedMeta { PadFilingServiceRows(meta: meta) }
        }
    }

    private var headline: some View {
        HStack(alignment: .firstTextBaseline, spacing: PadStyle.Space.medium) {
            Image(systemName: words.symbol)
                .foregroundStyle(words.tint)
                .font(.padTitle)
                .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: PadStyle.Space.tight) {
                Text(words.title).font(.padTitle)
                Text(words.detail).font(.padDetail).foregroundStyle(.secondary)
            }
            .accessibilityElement(children: .combine)
            .accessibilityAddTraits(.isHeader)
            Spacer(minLength: 0)
            if model.filedMeta != nil, state.authBlockedReason == nil { refresh }
        }
        .padRow()
    }

    private var refresh: some View {
        Button { Task { await model.syncIfFiled() } } label: {
            Group {
                if model.work == .sync { ProgressView() } else { Image(systemName: "arrow.clockwise") }
            }
            .frame(width: PadStyle.target, height: PadStyle.target)
        }
        .tint(PadTheme.accent)
        .disabled(model.work != nil)
        .accessibilityLabel("Update from Flight Service")
    }

    // MARK: Problems

    @ViewBuilder
    private var problemRow: some View {
        if let count = PadProblemCount.text(for: model.problems.values.flatMap { $0 }), !words.isOver {
            leadingRow(count.status, count.text, action: model.showFirstProblem)
        } else if !model.openItems.isEmpty {
            let count = model.openItems.count
            leadingRow(.note, count == 1 ? "1 item to fill in" : "\(count) items to fill in") {
                model.revealProblems()
                model.showFirstProblem()
            }
        }
    }

    private func leadingRow(_ status: PadStatus, _ text: String, action: @escaping () -> Void) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            Button(action: action) {
                HStack {
                    PadStatusLabel(status: status, text: text)
                    Spacer()
                    Text("Show").font(.padDetail).foregroundStyle(PadTheme.accent)
                }
                .padRow()
            }
            .buttonStyle(.plain)
            .accessibilityHint("Goes to the first one")
            PadDivider()
        }
    }

    // MARK: Signing in

    @ViewBuilder
    private var signIn: some View {
        if let reason = state.authBlockedReason, !words.isOver {
            PadFilingRow(model: model, place: .signIn) {
                PadRowLabel(text: "Not signed in", detail: reason).padRow()
            }
            PadDivider()
        }
    }

    // MARK: Activation

    @ViewBuilder
    private var activationTime: some View {
        if model.filedMeta?.status == .proposed, state.record.plan.flightRules == .vfr {
            PadControlRow(label: "Took off", detail: "UTC") {
                HStack(spacing: PadStyle.Space.medium) {
                    DatePicker(
                        "Took off, UTC", selection: $model.activationTime,
                        displayedComponents: [.date, .hourAndMinute]
                    )
                    .labelsHidden()
                    .environment(\.timeZone, .gmt)
                    .environment(\.locale, PadFilingClock.locale)
                    Button("Now") { model.activationTime = Date() }
                        .buttonStyle(.bordered)
                }
            }
            PadDivider()
        }
    }

    @ViewBuilder
    private var result: some View {
        if let failure = model.failure {
            PadDivider()
            PadStatusLabel(status: .stop, text: failure).padRow()
        } else if model.onNotice == nil, let notice = model.notice {
            PadDivider()
            PadStatusLabel(status: .note, text: notice).padRow()
        }
    }
}
