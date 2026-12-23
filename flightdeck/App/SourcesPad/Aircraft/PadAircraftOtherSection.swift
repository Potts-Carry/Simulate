import FlightDeckKit
import SwiftUI

/// Entries of Item 18 that every flight plan of the aircraft starts with.
struct PadAircraftOtherSection: View {
    let editor: PadAircraftEditor
    let state: VehicleEditorState

    private var defaults: Field18Defaults { state.vehicle.field18Defaults }

    var body: some View {
        let count = PadProblemCount.text(for: editor.otherProblems)
        PadClosableCard(
            title: "Other information", isOpen: editor.isOtherOpen, spokenSummary: count?.text ?? summary,
            toggle: { editor.isOtherOpen.toggle() }
        ) {
            if editor.isOtherOpen {
                EmptyView()
            } else if let count {
                PadStatusLabel(status: count.status, text: count.text)
            } else {
                Text(summary).font(.padDetail).foregroundStyle(.secondary).lineLimit(2)
            }
        } content: {
            ForEach(PadAircraftEditor.entries, id: \.indicator) { entry in
                PadAircraftRow(editor: editor, field: entry.field) { row(entry.indicator) }
                PadDivider()
            }
            PadAircraftRow(editor: editor, field: .field18) { PadCodeRow(code: state.encodedField18Preview) }
        }
    }

    private var summary: String {
        let filled = PadAircraftEditor.entries.map(\.indicator).filter { !value(of: $0).isEmpty }
        return filled.isEmpty ? "Nothing entered" : filled.map(\.label).joined(separator: ", ")
    }

    @ViewBuilder
    private func row(_ indicator: PadFilingIndicator) -> some View {
        switch indicator {
        case .per:
            PadMenuRow(
                label: indicator.label, detail: "Item 18, PER",
                selection: Binding { value(of: .per).uppercased() } set: { write($0, to: .per) }
            ) {
                Text("None").tag("")
                ForEach(["A", "B", "C", "D", "E", "H"], id: \.self) { Text($0).tag($0) }
            }
        case .pbn:
            PadTextRow(
                label: indicator.label, detail: "Item 18, PBN. Adds R to the equipment.", prompt: indicator.example,
                text: Binding { editor.performanceDraft } set: { editor.writePerformance($0) }
            )
            .padCodeKeyboard()
        case .sur, .sel, .orgn:
            typed(indicator).padCodeKeyboard()
        default:
            typed(indicator).keyboardType(.asciiCapable)
        }
    }

    private func typed(_ indicator: PadFilingIndicator) -> some View {
        let isCode = [.sur, .sel, .orgn].contains(indicator)
        let addsZ = [.nav, .com, .dat].contains(indicator)
        return PadTextRow(
            label: indicator.label,
            detail: "Item 18, \(indicator.rawValue.dropLast())" + (addsZ ? ". Adds Z to the equipment." : ""),
            prompt: indicator.example, isLong: !isCode,
            text: Binding { value(of: indicator) } set: { write(isCode ? $0.uppercased() : $0, to: indicator) }
        )
    }

    private func write(_ value: String, to indicator: PadFilingIndicator) {
        editor.send(.setField18Default(tag: indicator.rawValue, value: value))
    }

    private func value(of indicator: PadFilingIndicator) -> String {
        let text: String? = switch indicator {
        case .pbn: defaults.pbn.joined()
        case .sur: defaults.sur
        case .per: defaults.per
        case .nav: defaults.nav
        case .com: defaults.com
        case .dat: defaults.dat
        case .sel: defaults.sel
        case .opr: defaults.opr
        case .orgn: defaults.orgn
        default: nil
        }
        return (text ?? "").trimmingCharacters(in: .newlines)
    }
}
