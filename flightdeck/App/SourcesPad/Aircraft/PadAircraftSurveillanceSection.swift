import FlightDeckKit
import SwiftUI

/// Transponder, ADS-B and ADS-C.
struct PadAircraftSurveillanceSection: View {
    let editor: PadAircraftEditor
    let equipment: SurveillanceEquipment
    let sentAs: String
    @Binding var guide: PadIcaoReferenceSection?

    private var catalog: IcaoCodeCatalog { editor.catalog }

    var body: some View {
        @Bindable var editor = editor
        PadSection("Transponder and ADS-B", note: "ADS-B and ADS-C can only be filed together with a transponder.") {
            PadAircraftRow(editor: editor, field: .surveillance10b) {
                PadEquipmentChoiceRows(
                    label: "Transponder", chosen: equipment.transponder, codes: transponders,
                    noneDetail: catalog.surveillanceNil.detail, doc: catalog.transponderDoc(for:)
                ) { editor.send(.setTransponder($0)) }
            }
            PadDivider()
            PadEquipmentChoiceRows(
                label: "ADS-B, 1090 MHz", chosen: equipment.adsb1090, codes: Adsb1090Code.allCases,
                doc: catalog.adsb1090Doc(for:)
            ) { editor.send(.setAdsb1090($0)) }
            PadDivider()
            PadEquipmentChoiceRows(
                label: "ADS-B, 978 MHz (UAT)", chosen: equipment.adsbUat, codes: AdsbUatCode.allCases,
                doc: catalog.adsbUatDoc(for:)
            ) { editor.send(.setAdsbUat($0)) }
            PadDivider()
            PadDisclosureRow(label: "Less common data links", isOpen: $editor.showsRareSurveillance)
            if editor.showsRareSurveillance { rare }
            PadDivider()
            PadCodeRow(code: sentAs)
        } accessory: {
            PadAircraftGuideButton(section: .surveillance, guide: $guide)
        }
    }

    @ViewBuilder
    private var rare: some View {
        PadDivider()
        PadEquipmentChoiceRows(
            label: "ADS-B, VDL Mode 4", chosen: equipment.adsbVdl4, codes: AdsbVdl4Code.allCases,
            doc: catalog.adsbVdl4Doc(for:)
        ) { editor.send(.setAdsbVdl4($0)) }
        PadDivider()
        contract("D1", name: "ADS-C FANS 1/A", works: equipment.adscFansD1) { .setAdscFans($0) }
        PadDivider()
        contract("G1", name: "ADS-C ATN", works: equipment.adscAtnG1) { .setAdscAtn($0) }
    }

    @ViewBuilder
    private func contract(
        _ code: String, name: String, works: Bool?, _ action: @escaping (Bool?) -> VehicleEditorAction
    ) -> some View {
        let doc = catalog.adscDoc(for: code)
        PadSwitchRow(
            label: doc?.title ?? name, detail: doc?.detail,
            isOn: Binding { works != nil } set: { editor.send(action($0 ? works ?? true : nil)) }
        )
        if let works {
            PadDivider()
            PadConditionRow(label: "Condition", detail: "Code \(code)", works: works) { editor.send(action($0)) }
        }
    }

    private var transponders: [TransponderCode] {
        let listed = catalog.transponder.compactMap { TransponderCode(rawValue: $0.code) }
        return listed.isEmpty ? TransponderCode.allCases : listed
    }
}
