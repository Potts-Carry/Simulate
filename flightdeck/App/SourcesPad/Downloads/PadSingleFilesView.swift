import FlightDeckKit
import SwiftUI

/// Every published chart, plate volume and terrain region, to choose from one by one. What is chosen
/// here is kept whatever the areas are.
struct PadSingleFilesView: View {
    let store: AeroDataPackStore
    let onOpen: (ChartSet) -> Void

    var body: some View {
        List {
            Section {
                chartSet(.sectional)
                ForEach(PadDownloadProduct.charts) { PadProductDownloadRow(store: store, product: $0) }
                if store.listedSheetIds(in: .dtppVolumes).isEmpty {
                    PadProductDownloadRow(store: store, product: .plates)
                } else {
                    chartSet(.dtppVolumes)
                }
            } header: {
                PadListHeader(title: "Charts")
            } footer: {
                Text("What you choose here stays on this \(PadDevice.name), whatever your areas are.").font(.padNote)
            }
            Section {
                chartSet(.terrainGlobal)
                chartSet(.terrainRegions)
            } header: {
                PadListHeader(title: "Terrain")
            } footer: {
                Text("With a connection, terrain that is not on this \(PadDevice.name) is loaded while you look at it.")
                    .font(.padNote)
            }
        }
        .padList()
        .navigationTitle("Single files")
        .navigationBarTitleDisplayMode(.inline)
    }

    private func chartSet(_ set: ChartSet) -> some View {
        PadChartSetLinkRow(store: store, set: set) { onOpen(set) }
    }

    /// What was chosen one by one, in short.
    static func summary(of store: AeroDataPackStore) -> String {
        let count = OfflineProduct.allCases.reduce(0) { $0 + store.ownFiles(of: $1).count }
        return switch count {
        case 0: "Choose charts, plates and terrain one by one"
        case 1: "1 file chosen by itself"
        default: "\(count) files chosen one by one"
        }
    }
}
