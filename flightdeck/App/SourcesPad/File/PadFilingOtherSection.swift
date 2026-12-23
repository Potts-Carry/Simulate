import FlightDeckKit
import SwiftUI

/// Remarks for ATC and the coded entries of Item 18.
struct PadFilingOtherSection: View {
    let model: PadFilingModel
    let state: FlightPlanFormState
    let focus: FocusState<PadFilingField?>.Binding

    var body: some View {
        PadFilingClosableSection(model: model, group: .other, title: "Other information", summary: summary) {
            PadFilingGroupProblems(model: model, group: .other)
            PadFilingTextRow(model: model, field: .entry(.rmk), focus: focus, detail: state.field18RmkHint)
            ForEach(shownEntries) { indicator in
                PadDivider()
                row(for: indicator)
            }
            PadDivider()
            addMenu
            PadDivider()
            PadCodeRow(code: state.encodedField18)
        }
    }

    /// Entries that another value makes necessary are shown beside that value.
    private func isHere(_ indicator: PadFilingIndicator) -> Bool {
        PadFilingPlace.field(.entry(indicator)).group(in: state) == .other
    }

    private var entries: [PadFilingIndicator] {
        PadFilingIndicator.allCases.filter { $0 != .rmk && isHere($0) }
    }

    private var shownEntries: [PadFilingIndicator] {
        entries.filter {
            !$0.value(in: state.record.plan.field18).isEmpty || model.addedEntries.contains($0)
                || model.problems[.field(.entry($0))] != nil || model.drafts[.entry($0)] != nil
        }
    }

    private var summary: String {
        let filled = PadFilingIndicator.allCases.filter {
            isHere($0) && !$0.value(in: state.record.plan.field18).isEmpty
        }
        return filled.isEmpty ? "No remarks" : filled.map(\.label).joined(separator: ", ")
    }

    @ViewBuilder
    private func row(for indicator: PadFilingIndicator) -> some View {
        if indicator == .per {
            PadFilingRow(model: model, place: .field(.entry(.per))) {
                PadMenuRow(label: indicator.label, detail: "Item 18, PER", selection: performance) {
                    Text("None").tag("")
                    ForEach(["A", "B", "C", "D", "E", "H"], id: \.self) { Text($0).tag($0) }
                }
            }
        } else {
            PadFilingTextRow(
                model: model, field: .entry(indicator), focus: focus,
                detail: "Item 18, \(indicator.rawValue.dropLast())"
            )
        }
    }

    private var addMenu: some View {
        Menu {
            ForEach(entries.filter { !shownEntries.contains($0) }) { indicator in
                Button("\(indicator.label) (\(indicator.rawValue.dropLast()))") {
                    model.addedEntries.insert(indicator)
                    model.go(to: .field(.entry(indicator)))
                }
            }
        } label: {
            Text("Add an entry").font(.padBody).foregroundStyle(PadTheme.accent).padRow()
        }
    }

    private var performance: Binding<String> {
        Binding { PadFilingIndicator.per.value(in: state.record.plan.field18).uppercased() } set: {
            model.send(
                .setField18Subfield(tag: PadFilingIndicator.per.rawValue, value: $0), touching: .field(.entry(.per))
            )
        }
    }
}
