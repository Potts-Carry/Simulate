import FlightDeckKit
import SwiftUI

/// Explains the codes that a flight plan uses for equipment.
struct PadIcaoCodeReferenceSheet: View {
    let catalog: IcaoCodeCatalog
    @State var section: PadIcaoReferenceSection

    @Environment(\.dismiss) private var dismiss
    @State private var search = ""

    private var query: String { search.trimmingCharacters(in: .whitespacesAndNewlines) }

    /// The chosen part, or matches from all of them during a search.
    private var groups: [(title: String, docs: [IcaoCodeDoc])] {
        let all = query.isEmpty
            ? section.groups(in: catalog)
            : PadIcaoReferenceSection.allCases.flatMap { $0.groups(in: catalog) }
        return all.map { ($0.title, $0.docs.filter(matches)) }.filter { !$0.docs.isEmpty }
    }

    var body: some View {
        NavigationStack {
            PadPage {
                if query.isEmpty {
                    Picker("Part", selection: $section) {
                        ForEach(PadIcaoReferenceSection.allCases) { Text($0.title).tag($0) }
                    }
                    .pickerStyle(.segmented)
                }
                if groups.isEmpty {
                    PadSection {
                        PadPlaceholder(
                            kind: .empty, title: query.isEmpty ? "No explanations available" : "Nothing found",
                            message: query.isEmpty ? nil : "No code or meaning contains “\(query)”."
                        )
                    }
                }
                ForEach(groups, id: \.title) { group in
                    PadSection(group.title) {
                        ForEach(Array(group.docs.enumerated()), id: \.element.code) { index, doc in
                            if index > 0 { PadDivider() }
                            PadIcaoCodeRow(doc: doc)
                        }
                    }
                }
            }
            .searchable(
                text: $search, placement: .navigationBarDrawer(displayMode: .always), prompt: "Code or meaning"
            )
            .navigationTitle("Flight plan codes")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button("Done") { dismiss() }
                }
            }
        }
        .padSheet()
    }

    private func matches(_ doc: IcaoCodeDoc) -> Bool {
        query.isEmpty || [doc.code, doc.title, doc.detail, doc.reference].contains {
            $0.localizedCaseInsensitiveContains(query)
        }
    }
}
