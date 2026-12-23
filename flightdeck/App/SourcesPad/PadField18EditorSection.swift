import SwiftUI
import FlightDeckKit

/// Reusable ICAO Item 18 editor exposing RMK/, conditional triggers, canonical preview, and all
/// 23 ICAO Field 18 indicators in canonical transmission order (audits A-16, B-02..04, G-01, G-02).
struct PadField18EditorSection: View {
    let field18: Field18
    let encodedField18: String
    let rmkHint: String
    let onSetSubfield: (_ tag: String, _ value: String) -> Void

    @State private var showAllIndicators: Bool = false
    @State private var drafts: [String: String] = [:]
    @State private var debounceTask: Task<Void, Never>?
    @FocusState private var focusedTag: String?

    private struct Spec: Identifiable {
        let tag: String
        let prompt: String
        let uppercase: Bool
        var id: String { tag }
    }

    private static let specs: [Spec] = [
        Spec(tag: "STS/", prompt: "STS/ Special Handling (e.g. HEAD MEDEVAC)", uppercase: true),
        Spec(tag: "PBN/", prompt: "PBN/ RNAV/RNP Codes (max 8, auto-adds R)", uppercase: true),
        Spec(tag: "NAV/", prompt: "NAV/ Other Navigation (auto-adds Z)", uppercase: false),
        Spec(tag: "COM/", prompt: "COM/ Other Comms (auto-adds Z)", uppercase: false),
        Spec(tag: "DAT/", prompt: "DAT/ Data Link (auto-adds Z)", uppercase: false),
        Spec(tag: "SUR/", prompt: "SUR/ Other Surveillance", uppercase: false),
        Spec(tag: "DEP/", prompt: "DEP/ Non-standard Departure Detail", uppercase: true),
        Spec(tag: "DEST/", prompt: "DEST/ Non-standard Destination Detail", uppercase: true),
        Spec(tag: "DOF/", prompt: "DOF/ Date of Flight (YYMMDD)", uppercase: true),
        Spec(tag: "REG/", prompt: "REG/ Aircraft Registration", uppercase: true),
        Spec(tag: "EET/", prompt: "EET/ FIR or Fix Elapsed Times (e.g. KZNY0045)", uppercase: true),
        Spec(tag: "SEL/", prompt: "SEL/ SELCAL Code", uppercase: true),
        Spec(tag: "TYP/", prompt: "TYP/ Non-standard Aircraft Type", uppercase: false),
        Spec(tag: "CODE/", prompt: "CODE/ 6-Hex Aircraft Address", uppercase: true),
        Spec(tag: "DLE/", prompt: "DLE/ Enroute Delay (e.g. MXE0030)", uppercase: true),
        Spec(tag: "OPR/", prompt: "OPR/ Operating Agency", uppercase: false),
        Spec(tag: "ORGN/", prompt: "ORGN/ 8-Letter AFTN Originator", uppercase: true),
        Spec(tag: "PER/", prompt: "PER/ Aircraft Performance (A/B/C/D/E/H)", uppercase: true),
        Spec(tag: "ALTN/", prompt: "ALTN/ Non-standard Alternate Detail", uppercase: true),
        Spec(tag: "RALT/", prompt: "RALT/ Enroute Alternate Aerodrome", uppercase: true),
        Spec(tag: "TALT/", prompt: "TALT/ Take-off Alternate Aerodrome", uppercase: true),
        Spec(tag: "RIF/", prompt: "RIF/ Revised Destination Route", uppercase: true),
        Spec(tag: "RMK/", prompt: "RMK/ ATC Remarks", uppercase: false),
    ]

    private var populatedCount: Int {
        Self.specs.filter { !wireValue(for: $0.tag, in: field18).isEmpty }.count
    }

    var body: some View {
        Group {
            TextField("Field 18 RMK/ (Sent to ATC)", text: subfieldBinding("RMK/", uppercase: false))
                .focused($focusedTag, equals: "RMK/")
                .onSubmit { commitTag("RMK/") }
                .keyboardType(.asciiCapable)
                .autocorrectionDisabled(true)
            Text(rmkHint).font(.caption2).foregroundStyle(.secondary)

            LabeledContent("Canonical Field 18") {
                Text(encodedField18)
                    .font(.caption.monospaced())
                    .foregroundStyle(.secondary)
                    .multilineTextAlignment(.trailing)
            }

            DisclosureGroup("All Field 18 Indicators (\(populatedCount)/23)", isExpanded: $showAllIndicators) {
                ForEach(Self.specs) { spec in
                    if spec.tag == "PER/" {
                        Picker("PER/ Aircraft Performance", selection: Binding(
                            get: { (field18.per ?? "").trimmingCharacters(in: .whitespacesAndNewlines).uppercased() },
                            set: { onSetSubfield("PER/", $0) }
                        )) {
                            Text("None").tag("")
                            ForEach(["A", "B", "C", "D", "E", "H"], id: \.self) { code in
                                Text(code).tag(code)
                            }
                        }
                    } else {
                        TextField(spec.prompt, text: subfieldBinding(spec.tag, uppercase: spec.uppercase))
                            .focused($focusedTag, equals: spec.tag)
                            .onSubmit { commitTag(spec.tag) }
                            .textInputAutocapitalization(spec.uppercase ? .characters : .never)
                            .keyboardType(.asciiCapable)
                            .autocorrectionDisabled(true)
                    }
                }
            }
            .onAppear {
                syncAllDrafts(from: field18)
                if Self.specs.contains(where: { $0.tag != "RMK/" && !wireValue(for: $0.tag, in: field18).isEmpty }) {
                    showAllIndicators = true
                }
            }
            .onChange(of: field18) { _, updated in
                syncAllDrafts(from: updated)
            }
            .onChange(of: focusedTag) { oldTag, _ in
                debounceTask?.cancel()
                debounceTask = nil
                if let oldTag {
                    commitTag(oldTag)
                }
            }
            .onDisappear {
                debounceTask?.cancel()
                debounceTask = nil
                if let focusedTag {
                    commitTag(focusedTag)
                }
            }
        }
    }

    private func subfieldBinding(_ tag: String, uppercase: Bool) -> Binding<String> {
        Binding(
            get: { drafts[tag] ?? wireValue(for: tag, in: field18) },
            set: { next in
                let formatted = uppercase ? next.uppercased() : next
                drafts[tag] = formatted
                scheduleDebouncedCommit(for: tag)
            }
        )
    }

    private func scheduleDebouncedCommit(for tag: String) {
        debounceTask?.cancel()
        debounceTask = Task { @MainActor in
            try? await Task.sleep(for: .milliseconds(550))
            guard !Task.isCancelled else { return }
            commitTag(tag)
        }
    }

    private func commitTag(_ tag: String) {
        guard let spec = Self.specs.first(where: { $0.tag == tag }),
              let raw = drafts[tag] else { return }
        let wire = wireValue(for: tag, in: field18)
        let normalized = Self.normalizedDraft(raw, tag: tag, uppercase: spec.uppercase)
        if normalized != wire {
            onSetSubfield(tag, raw)
        }
    }

    private func syncAllDrafts(from f18: Field18) {
        for spec in Self.specs {
            if spec.tag == focusedTag { continue }
            let wire = wireValue(for: spec.tag, in: f18)
            let localNormalized = Self.normalizedDraft(drafts[spec.tag] ?? "", tag: spec.tag, uppercase: spec.uppercase)
            if drafts[spec.tag] == nil || localNormalized != wire {
                drafts[spec.tag] = wire
            }
        }
    }

    private static func normalizedDraft(_ raw: String, tag: String, uppercase: Bool) -> String {
        switch tag {
        case "STS/", "EET/", "DLE/":
            return raw.uppercased().split(whereSeparator: \.isWhitespace).map(String.init).joined(separator: " ")
        case "PBN/":
            return raw.uppercased().filter { !$0.isWhitespace }
        default:
            let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
            return uppercase ? trimmed.uppercased() : trimmed
        }
    }

    private func wireValue(for tag: String, in f18: Field18) -> String {
        switch tag {
        case "STS/": return f18.sts.joined(separator: " ")
        case "PBN/": return f18.pbn.joined()
        case "NAV/": return f18.nav ?? ""
        case "COM/": return f18.com ?? ""
        case "DAT/": return f18.dat ?? ""
        case "SUR/": return f18.sur ?? ""
        case "DEP/": return f18.dep ?? ""
        case "DEST/": return f18.dest ?? ""
        case "DOF/": return f18.dof ?? ""
        case "REG/": return f18.reg ?? ""
        case "EET/": return f18.eet.joined(separator: " ")
        case "SEL/": return f18.sel ?? ""
        case "TYP/": return f18.typ ?? ""
        case "CODE/": return f18.code ?? ""
        case "DLE/": return f18.dle.joined(separator: " ")
        case "OPR/": return f18.opr ?? ""
        case "ORGN/": return f18.orgn ?? ""
        case "PER/": return f18.per ?? ""
        case "ALTN/": return f18.altn ?? ""
        case "RALT/": return f18.ralt ?? ""
        case "TALT/": return f18.talt ?? ""
        case "RIF/": return f18.rif ?? ""
        case "RMK/": return f18.rmk ?? ""
        default: return ""
        }
    }
}
