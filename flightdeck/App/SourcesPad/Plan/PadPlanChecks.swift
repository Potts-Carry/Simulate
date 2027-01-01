import FlightDeckKit
import SwiftUI

/// What was checked for this flight, problems first. Passed checks are counted and open on request.
struct PadPlanChecksSection: View {
    let controller: FlightDeckController
    let slot: PlanSlotId
    let onOpen: (PlanFinding.Subject) -> Void
    @State private var showsPassed = false

    var body: some View {
        if let evaluation = controller.planEvaluation(for: slot) {
            let open = Self.byUrgency(evaluation.findings.filter { $0.severity != .clear })
            let passed = evaluation.findings.filter { $0.severity == .clear }
            PadSection("Checks") {
                ForEach(open) { finding in
                    if finding.id != open.first?.id { PadDivider(inset: PadPlanFindingRow.textInset) }
                    PadPlanFindingRow(finding: finding) { onOpen(finding.subject) }
                }
                if !passed.isEmpty {
                    if !open.isEmpty { PadDivider(inset: PadPlanFindingRow.textInset) }
                    passedRow(count: passed.count)
                    if showsPassed {
                        ForEach(passed) { finding in
                            PadDivider(inset: PadPlanFindingRow.textInset)
                            PadPlanFindingRow(finding: finding) { onOpen(finding.subject) }
                        }
                    }
                }
            } accessory: {
                if controller.planning.isLoadingWeather { PadSpinner() }
            }
        } else if controller.planning.problems[slot] == nil {
            PadSection("Checks") { PadPlaceholder(kind: .loading, title: "Checking the flight") }
        }
    }

    private func passedRow(count: Int) -> some View {
        Button {
            withAnimation(.snappy) { showsPassed.toggle() }
        } label: {
            HStack(spacing: PadStyle.Space.medium) {
                PadSymbolLabel {
                    Image(systemName: PadStatus.good.symbol).foregroundStyle(PadStatus.good.tint).accessibilityHidden(true)
                } words: {
                    Text(count == 1 ? "1 check passed" : "\(count) checks passed").font(.padBody)
                }
                Spacer()
                PadDisclosure(isOpen: showsPassed)
            }
            .padRow()
        }
        .buttonStyle(.plain)
        .accessibilityValue(showsPassed ? "Expanded" : "Collapsed")
    }

    private static func byUrgency(_ findings: [PlanFinding]) -> [PlanFinding] {
        let order = PlanFinding.Severity.allCases
        return order.flatMap { severity in findings.filter { $0.severity == severity } }
    }
}

struct PadPlanFindingRow: View {
    static let symbolWidth: CGFloat = 24
    static let textInset = PadStyle.Space.large + symbolWidth + PadStyle.Space.medium

    let finding: PlanFinding
    let onOpen: () -> Void

    var body: some View {
        Button(action: onOpen) {
            HStack(alignment: .firstTextBaseline, spacing: PadStyle.Space.medium) {
                PadSymbolLabel {
                    Image(systemName: finding.severity.status.symbol)
                        .foregroundStyle(finding.severity.status.tint)
                        .accessibilityLabel(finding.severity.status.spoken)
                } words: {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(finding.title).font(.padBody)
                        Text(finding.detail).font(.padDetail).foregroundStyle(.secondary)
                    }
                    .multilineTextAlignment(.leading)
                }
                Spacer(minLength: PadStyle.Space.small)
                PadDisclosure()
            }
            .padRow()
        }
        .buttonStyle(.plain)
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.isButton)
    }
}
