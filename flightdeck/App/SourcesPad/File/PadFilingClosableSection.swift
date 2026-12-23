import FlightDeckKit
import SwiftUI

/// A group of the form that is seldom needed. Closed, it counts its problems or says what is in it.
struct PadFilingClosableSection<Content: View>: View {
    let model: PadFilingModel
    let group: PadFilingGroup
    let title: String
    let summary: String
    @ViewBuilder let content: Content

    private var isOpen: Bool { model.openGroups.contains(group) }

    var body: some View {
        let count = PadProblemCount.text(for: model.problems(in: group))
        PadClosableCard(
            title: title, isOpen: isOpen, spokenSummary: count?.text ?? summary, toggle: toggle
        ) {
            if isOpen {
                EmptyView()
            } else if let count {
                PadStatusLabel(status: count.status, text: count.text)
            } else {
                Text(summary).font(.padDetail).foregroundStyle(.secondary).lineLimit(2)
            }
        } content: {
            content
        }
    }

    private func toggle() {
        if isOpen {
            model.openGroups.remove(group)
        } else {
            model.openGroups.insert(group)
        }
    }
}
