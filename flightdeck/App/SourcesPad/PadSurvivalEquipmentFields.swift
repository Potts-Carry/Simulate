import SwiftUI
import FlightDeckKit

/// Shared Item 19 Survival Equipment editor & external-amendment display (audit D-03).
/// Reads directly from Rust `SurvivalAndAppearance` so external FS21 amendments never leave stale UI state.
struct PadSurvivalEquipmentFields: View {
    let sar: SurvivalAndAppearance
    let onEmergencyRadios: (_ vhf: Bool, _ uhf: Bool, _ elba: Bool) -> Void
    let onSurvivalEquipment: (_ polar: Bool, _ desert: Bool, _ maritime: Bool, _ jungle: Bool) -> Void
    let onLifeJackets: (_ light: Bool, _ fluorescent: Bool, _ uhf: Bool, _ vhf: Bool) -> Void
    let onDinghies: (Dinghies?) -> Void

    @State private var dinghyColorDraft: String = ""

    var body: some View {
        Group {
            LabeledContent("Item 19 Summary") {
            Text(summaryText)
                .font(.caption.monospaced())
                .foregroundStyle(.secondary)
                .multilineTextAlignment(.trailing)
        }

        DisclosureGroup("Emergency Radios (VHF / UHF / ELBA)") {
            Toggle("VHF (30–300 MHz)", isOn: Binding(
                get: { sar.emergencyRadios.vhf },
                set: { onEmergencyRadios($0, sar.emergencyRadios.uhf, sar.emergencyRadios.elba) }
            ))
            Toggle("UHF (300 MHz–3 GHz)", isOn: Binding(
                get: { sar.emergencyRadios.uhf },
                set: { onEmergencyRadios(sar.emergencyRadios.vhf, $0, sar.emergencyRadios.elba) }
            ))
            Toggle("ELBA / ELT Emergency Beacon", isOn: Binding(
                get: { sar.emergencyRadios.elba },
                set: { onEmergencyRadios(sar.emergencyRadios.vhf, sar.emergencyRadios.uhf, $0) }
            ))
        }

        DisclosureGroup("Survival Equipment (P / D / M / J)") {
            Toggle("P — Polar", isOn: Binding(
                get: { sar.survivalEquipment.polar },
                set: { onSurvivalEquipment($0, sar.survivalEquipment.desert, sar.survivalEquipment.maritime, sar.survivalEquipment.jungle) }
            ))
            Toggle("D — Desert", isOn: Binding(
                get: { sar.survivalEquipment.desert },
                set: { onSurvivalEquipment(sar.survivalEquipment.polar, $0, sar.survivalEquipment.maritime, sar.survivalEquipment.jungle) }
            ))
            Toggle("M — Maritime", isOn: Binding(
                get: { sar.survivalEquipment.maritime },
                set: { onSurvivalEquipment(sar.survivalEquipment.polar, sar.survivalEquipment.desert, $0, sar.survivalEquipment.jungle) }
            ))
            Toggle("J — Jungle", isOn: Binding(
                get: { sar.survivalEquipment.jungle },
                set: { onSurvivalEquipment(sar.survivalEquipment.polar, sar.survivalEquipment.desert, sar.survivalEquipment.maritime, $0) }
            ))
        }

        DisclosureGroup("Life Jackets (L / F / U / V)") {
            Toggle("L — Light", isOn: Binding(
                get: { sar.jackets.light },
                set: { onLifeJackets($0, sar.jackets.fluorescent, sar.jackets.uhf, sar.jackets.vhf) }
            ))
            Toggle("F — Fluorescent (Fluorescein Dye)", isOn: Binding(
                get: { sar.jackets.fluorescent },
                set: { onLifeJackets(sar.jackets.light, $0, sar.jackets.uhf, sar.jackets.vhf) }
            ))
            Toggle("U — UHF Radio", isOn: Binding(
                get: { sar.jackets.uhf },
                set: { onLifeJackets(sar.jackets.light, sar.jackets.fluorescent, $0, sar.jackets.vhf) }
            ))
            Toggle("V — VHF Radio", isOn: Binding(
                get: { sar.jackets.vhf },
                set: { onLifeJackets(sar.jackets.light, sar.jackets.fluorescent, sar.jackets.uhf, $0) }
            ))
        }

        Toggle("Dinghies Carried", isOn: Binding(
            get: { sar.dinghies != nil },
            set: { enabled in
                if enabled {
                    let initial = Dinghies(count: 1, capacity: 4, covered: true, color: "ORANGE")
                    dinghyColorDraft = initial.color
                    onDinghies(initial)
                } else {
                    dinghyColorDraft = ""
                    onDinghies(nil)
                }
            }
        ))

        if let d = sar.dinghies {
            Stepper(
                value: Binding(
                    get: { Int(d.count) },
                    set: { next in
                        let clamped = UInt8(min(max(next, 1), 99))
                        onDinghies(Dinghies(count: clamped, capacity: d.capacity, covered: d.covered, color: d.color))
                    }
                ),
                in: 1...99
            ) {
                HStack {
                    Text("Number of Dinghies")
                    Spacer()
                    Text("\(d.count)")
                        .font(.body.monospacedDigit())
                        .foregroundStyle(.secondary)
                }
            }

            Stepper(
                value: Binding(
                    get: { Int(d.capacity) },
                    set: { next in
                        let clamped = UInt16(min(max(next, 1), 999))
                        onDinghies(Dinghies(count: d.count, capacity: clamped, covered: d.covered, color: d.color))
                    }
                ),
                in: 1...999
            ) {
                HStack {
                    Text("Total Dinghy Capacity (Persons)")
                    Spacer()
                    Text("\(d.capacity)")
                        .font(.body.monospacedDigit())
                        .foregroundStyle(.secondary)
                }
            }

            Toggle("Dinghies Covered", isOn: Binding(
                get: { d.covered },
                set: { covered in
                    onDinghies(Dinghies(count: d.count, capacity: d.capacity, covered: covered, color: d.color))
                }
            ))

            TextField("Dinghy Color (e.g. ORANGE)", text: Binding(
                get: { dinghyColorDraft },
                set: { raw in
                    let sanitized = Self.sanitizeDinghyColor(raw)
                    dinghyColorDraft = sanitized
                    onDinghies(Dinghies(count: d.count, capacity: d.capacity, covered: d.covered, color: sanitized))
                }
            ))
            .textInputAutocapitalization(.characters)
            .keyboardType(.asciiCapable)
            .autocorrectionDisabled(true)
            }
        }
        .onAppear {
            dinghyColorDraft = sar.dinghies?.color ?? ""
        }
        .onChange(of: sar.dinghies?.color) { _, next in
            let external = next ?? ""
            if Self.sanitizeDinghyColor(dinghyColorDraft).trimmingCharacters(in: .whitespaces)
                != external.trimmingCharacters(in: .whitespaces)
            {
                dinghyColorDraft = external
            }
        }
    }

    private var summaryText: String {
        var parts: [String] = []
        let r = [
            sar.emergencyRadios.uhf ? "U" : "",
            sar.emergencyRadios.vhf ? "V" : "",
            sar.emergencyRadios.elba ? "E" : "",
        ].joined()
        if !r.isEmpty { parts.append("R/\(r)") }

        let s = [
            sar.survivalEquipment.polar ? "P" : "",
            sar.survivalEquipment.desert ? "D" : "",
            sar.survivalEquipment.maritime ? "M" : "",
            sar.survivalEquipment.jungle ? "J" : "",
        ].joined()
        if !s.isEmpty { parts.append("S/\(s)") }

        let j = [
            sar.jackets.light ? "L" : "",
            sar.jackets.fluorescent ? "F" : "",
            sar.jackets.uhf ? "U" : "",
            sar.jackets.vhf ? "V" : "",
        ].joined()
        if !j.isEmpty { parts.append("J/\(j)") }

        if let d = sar.dinghies {
            let cov = d.covered ? " C" : ""
            let col = d.color.trimmingCharacters(in: .whitespacesAndNewlines)
            let colPart = col.isEmpty ? "" : " \(col)"
            parts.append("D/\(d.count) \(d.capacity)\(cov)\(colPart)")
        }
        return parts.isEmpty ? "None declared" : parts.joined(separator: " · ")
    }

    private static func sanitizeDinghyColor(_ raw: String) -> String {
        let filtered = raw.uppercased().filter { ch in
            (ch >= "A" && ch <= "Z") || ch == " "
        }
        return String(filtered.prefix(20))
    }
}
