import FlightDeckKit
import SwiftUI

/// Radio, navigation and approach equipment on board.
struct PadAircraftRadioSection: View {
    let editor: PadAircraftEditor
    let state: VehicleEditorState
    @Binding var guide: PadIcaoReferenceSection?

    private var fitted: [EquipmentToggle<ComNavCode>] {
        let order = PadAircraftRadioCatalog.docs(in: editor.catalog).map(\.code)
        return state.vehicle.avionics.comNav.entries.sorted {
            (order.firstIndex(of: $0.code.rawValue) ?? order.count) < (order.firstIndex(of: $1.code.rawValue) ?? order.count)
        }
    }

    var body: some View {
        PadSection("Radios and navigation") {
            PadAircraftRow(editor: editor, field: .equipment10a) {
                NavigationLink {
                    PadAircraftRadioCatalog(editor: editor)
                } label: {
                    PadValueRow(
                        label: "Equipment on board", value: fitted.isEmpty ? "None" : "\(fitted.count)", opens: true
                    )
                }
                .buttonStyle(.plain)
            }
            ForEach(fitted, id: \.code) { entry in
                PadDivider()
                PadConditionRow(
                    label: editor.catalog.comNavDoc(for: entry.code)?.title ?? entry.code.rawValue,
                    detail: "Code \(entry.code.rawValue)", works: entry.serviceable
                ) { works in
                    editor.send(.setComNavCode(code: entry.code, installed: true, serviceable: works))
                }
            }
            PadDivider()
            PadCodeRow(code: state.encoded10aPreview)
        } accessory: {
            PadAircraftGuideButton(section: .comNav, guide: $guide)
        }
    }
}
