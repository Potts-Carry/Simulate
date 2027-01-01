import FlightDeckKit
import SwiftUI

/// One area: where it reaches, and what is kept for it.
struct PadOfflineAreaView: View {
    let store: AeroDataPackStore
    let area: OfflineArea

    @Environment(\.dismiss) private var dismiss
    @State private var drawn: PadCoverageItem?
    @State private var terrain: Int64?
    @State private var leaving: OfflineArea?

    var body: some View {
        let status = store.status(of: area)
        List {
            if let drawn {
                Section {
                    PadCoverageMap(items: [drawn], selectedIds: .constant([]))
                        .frame(height: 300)
                        .listRowInsets(EdgeInsets())
                        .listRowBackground(Color.padCard)
                }
            }
            Section {
                PadOfflineAreaRow(store: store, area: area, title: "In total")
                ForEach(OfflineProduct.allCases.filter(store.subscriptions.offline.products.contains), id: \.self) { product in
                    PadValueRow(label: product.title, value: size(of: product, status)).padListRow(padded: false)
                }
            } footer: {
                Text(note).font(.padNote)
            }
            Section {
                PadActionRow(title: "Remove this area", role: .destructive) { leaving = area }
                    .padListRow(padded: false)
            }
        }
        .padList()
        .navigationTitle(area.title)
        .navigationBarTitleDisplayMode(.inline)
        .onAppear { drawn = drawn ?? PadCoverageItem(area, state: .installed) }
        .task(id: store.areaTerrainBytes) { terrain = await store.terrainBytes(of: area) }
        .padAreaRemoval($leaving, from: store) { dismiss() }
    }

    private func size(of product: OfflineProduct, _ status: OfflineAreaStatus) -> String {
        if status.state == .unknown { return "Not known yet" }
        guard status.available.contains(product) else { return "Not available" }
        let bytes = store.offlinePlan.areas.first { $0.id == area.id }?.products.first { $0.product == product }?.bytes ?? 0
        guard product == .terrain, bytes == 0 else { return PadDownloadWords.size(bytes) }
        return terrain.map(PadDownloadWords.size) ?? "Not downloaded"
    }

    private var note: String {
        let end = area.untilS.map {
            "It stays until \(PadDownloadWords.day(Date(timeIntervalSince1970: $0))), two days after the flight."
        } ?? "It stays until you remove it."
        return "\(end) A file that several areas need is downloaded once."
    }
}
