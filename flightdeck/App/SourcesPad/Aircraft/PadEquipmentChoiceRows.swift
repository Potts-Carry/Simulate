import FlightDeckKit
import SwiftUI

/// Equipment of which an aircraft has one kind or none, and whether it works.
struct PadEquipmentChoiceRows<Code>: View
where Code: RawRepresentable<String> & Codable & Sendable & Hashable {
    let label: String
    let chosen: EquipmentToggle<Code>?
    let codes: [Code]
    var noneDetail = ""
    let doc: (Code) -> IcaoCodeDoc?
    let onChange: (EquipmentToggle<Code>?) -> Void

    var body: some View {
        PadMenuRow(label: label, detail: detail, selection: selection) {
            Text("None").tag(Code?.none)
            ForEach(codes, id: \.self) { code in
                Text(doc(code).map { "\($0.title), \(code.rawValue)" } ?? code.rawValue).tag(Code?.some(code))
            }
        }
        if let chosen {
            PadDivider()
            PadConditionRow(label: "Condition", detail: "Code \(chosen.code.rawValue)", works: chosen.serviceable) {
                onChange(EquipmentToggle(code: chosen.code, serviceable: $0))
            }
        }
    }

    private var detail: String? {
        let text = chosen.map { doc($0.code)?.detail ?? "" } ?? noneDetail
        return text.isEmpty ? nil : text
    }

    private var selection: Binding<Code?> {
        Binding { chosen?.code } set: { code in onChange(code.map { EquipmentToggle(code: $0) }) }
    }
}
