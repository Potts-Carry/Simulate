import FlightDeckKit
import SwiftUI

/// All radio and navigation equipment that a flight plan can name, to choose what is on board.
struct PadAircraftRadioCatalog: View {
    let editor: PadAircraftEditor

    var body: some View {
        let docs = Self.docs(in: editor.catalog)
        PadPage {
            PadProblemList(problems: editor.problems(at: .equipment10a))
            section("Common", docs.filter(\.common))
            section("Data link, satellite voice and others", docs.filter { !$0.common })
        }
        .navigationTitle("Equipment on board")
        .navigationBarTitleDisplayMode(.inline)
    }

    /// The codes themselves when their explanations could not be loaded.
    static func docs(in catalog: IcaoCodeCatalog) -> [IcaoCodeDoc] {
        guard catalog.comNav.isEmpty else { return catalog.comNav }
        return [ComNavCode.S, .G, .D, .O, .L, .B, .R, .Z, .Y, .W, .H, .I, .N].map {
            IcaoCodeDoc(code: $0.rawValue, title: $0.rawValue, detail: "", reference: "", common: true)
        }
    }

    @ViewBuilder
    private func section(_ title: String, _ docs: [IcaoCodeDoc]) -> some View {
        if !docs.isEmpty {
            PadSection(title) {
                ForEach(Array(docs.enumerated()), id: \.element.code) { index, doc in
                    if index > 0 { PadDivider() }
                    if let code = ComNavCode(rawValue: doc.code) { row(doc, code) }
                }
            }
        }
    }

    private func row(_ doc: IcaoCodeDoc, _ code: ComNavCode) -> some View {
        let entry = editor.vehicle?.avionics.comNav.entries.first { $0.code == code }
        return PadSwitchRow(
            label: doc.title, detail: doc.detail.isEmpty ? nil : "Code \(doc.code). \(doc.detail)",
            isOn: Binding { entry != nil } set: { isFitted in
                editor.send(.setComNavCode(code: code, installed: isFitted, serviceable: entry?.serviceable ?? true))
            }
        )
    }
}
