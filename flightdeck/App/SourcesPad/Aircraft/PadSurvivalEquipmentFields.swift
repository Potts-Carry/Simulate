import FlightDeckKit
import SwiftUI

/// Radios, survival equipment, life jackets and dinghies that searchers are told about.
struct PadSurvivalEquipmentFields: View {
    let sar: SurvivalAndAppearance
    let onEmergencyRadios: (_ vhf: Bool, _ uhf: Bool, _ elba: Bool) -> Void
    let onSurvivalEquipment: (_ polar: Bool, _ desert: Bool, _ maritime: Bool, _ jungle: Bool) -> Void
    let onLifeJackets: (_ light: Bool, _ fluorescent: Bool, _ uhf: Bool, _ vhf: Bool) -> Void
    let onDinghies: (Dinghies?) -> Void

    var body: some View {
        PadChecklistRow(label: "Emergency radio", items: radios)
        PadDivider()
        PadChecklistRow(label: "Survival equipment", items: survival)
        PadDivider()
        PadChecklistRow(label: "Life jackets", items: jackets)
        PadDivider()
        PadDinghyRows(dinghies: sar.dinghies, onChange: onDinghies)
    }

    /// Everything on board, in words.
    var carried: [String] {
        (radios + survival + jackets).filter(\.isOn).map(\.name) + (sar.dinghies == nil ? [] : ["Dinghies"])
    }

    private var radios: [PadChecklistItem] {
        func set(_ change: (inout EmergencyRadios) -> Void) {
            var radios = sar.emergencyRadios
            change(&radios)
            onEmergencyRadios(radios.vhf, radios.uhf, radios.elba)
        }
        let radios = sar.emergencyRadios
        return [
            PadChecklistItem(name: "Emergency beacon (ELT)", isOn: radios.elba) { set { $0.elba.toggle() } },
            PadChecklistItem(name: "VHF radio, 121.5 MHz", isOn: radios.vhf) { set { $0.vhf.toggle() } },
            PadChecklistItem(name: "UHF radio, 243.0 MHz", isOn: radios.uhf) { set { $0.uhf.toggle() } },
        ]
    }

    private var survival: [PadChecklistItem] {
        func set(_ change: (inout SurvivalEquipment) -> Void) {
            var kit = sar.survivalEquipment
            change(&kit)
            onSurvivalEquipment(kit.polar, kit.desert, kit.maritime, kit.jungle)
        }
        let kit = sar.survivalEquipment
        return [
            PadChecklistItem(name: "Polar", isOn: kit.polar) { set { $0.polar.toggle() } },
            PadChecklistItem(name: "Desert", isOn: kit.desert) { set { $0.desert.toggle() } },
            PadChecklistItem(name: "Maritime", isOn: kit.maritime) { set { $0.maritime.toggle() } },
            PadChecklistItem(name: "Jungle", isOn: kit.jungle) { set { $0.jungle.toggle() } },
        ]
    }

    private var jackets: [PadChecklistItem] {
        func set(_ change: (inout LifeJackets) -> Void) {
            var jackets = sar.jackets
            change(&jackets)
            onLifeJackets(jackets.light, jackets.fluorescent, jackets.uhf, jackets.vhf)
        }
        let jackets = sar.jackets
        return [
            PadChecklistItem(name: "With light", isOn: jackets.light) { set { $0.light.toggle() } },
            PadChecklistItem(name: "With dye", isOn: jackets.fluorescent) { set { $0.fluorescent.toggle() } },
            PadChecklistItem(name: "With VHF radio", isOn: jackets.vhf) { set { $0.vhf.toggle() } },
            PadChecklistItem(name: "With UHF radio", isOn: jackets.uhf) { set { $0.uhf.toggle() } },
        ]
    }
}
