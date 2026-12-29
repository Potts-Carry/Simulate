import FlightDeckKit
import SwiftUI

/// Charts, navigation data and terrain kept on this iPad. What was downloaded once is replaced by
/// each new edition before it takes effect.
struct PadDataDownloadsSheet: View {
    let controller: FlightDeckController
    var mapCenterLatitude: Double = 39.5
    var mapCenterLongitude: Double = -105.0

    @Environment(\.dismiss) private var dismiss
    @State private var path = PadDownloadsPage.launchPath
    @State private var check = PadDownloadCheck()

    private var store: AeroDataPackStore { controller.dataPackStore }

    var body: some View {
        NavigationStack(path: $path) {
            List {
                PadDownloadsStatusSection(store: store, check: check)
                PadDownloadQueueSection(store: store)
                Section {
                    chartSet(.sectional)
                    ForEach(PadDownloadProduct.charts) { PadProductDownloadRow(store: store, product: $0) }
                } header: {
                    PadListHeader(title: "Charts")
                }
                Section {
                    PadProductDownloadRow(store: store, product: .airports)
                    PadProductDownloadRow(store: store, product: .procedures)
                    if store.listedSheetIds(in: .dtppVolumes).isEmpty {
                        PadProductDownloadRow(store: store, product: .plates)
                    } else {
                        chartSet(.dtppVolumes)
                    }
                } header: {
                    PadListHeader(title: "Navigation data")
                } footer: {
                    Text("The FAA publishes navigation data every 28 days and charts every 56 days.")
                        .font(.padNote)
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
                Section {
                    PadLinkRow(label: "Advanced", detail: "Download server, older data, test date") {
                        path.append(.advanced)
                    }
                    .padListRow(padded: false)
                }
            }
            .padList()
            .navigationTitle("Downloads")
            .navigationBarTitleDisplayMode(.inline)
            .navigationDestination(for: PadDownloadsPage.self) { page in
                switch page {
                case .chartSet(let set): PadChartSetView(store: store, set: set)
                case .advanced: PadDownloadsAdvancedView(store: store)
                }
            }
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button("Done") { dismiss() }
                }
            }
            .refreshable { await check.run(store) }
            .task { await check.run(store) }
        }
        .padSheet()
    }

    private func chartSet(_ set: ChartSet) -> some View {
        PadChartSetLinkRow(store: store, set: set) { path.append(.chartSet(set)) }
    }
}
