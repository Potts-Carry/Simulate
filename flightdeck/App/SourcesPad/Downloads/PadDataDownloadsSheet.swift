import FlightDeckKit
import SwiftUI

/// Charts, navigation data and terrain kept on this iPad: what, and where. What was downloaded once
/// is replaced by each new edition before it takes effect.
struct PadDataDownloadsSheet: View {
    let controller: FlightDeckController

    @Environment(\.dismiss) private var dismiss
    @State private var path = PadDownloadsPage.launchPath
    @State private var check = PadDownloadCheck()
    @State private var isAddingArea = PadDownloadsPage.isAddingAreaAtLaunch

    private var store: AeroDataPackStore { controller.dataPackStore }

    var body: some View {
        NavigationStack(path: $path) {
            List {
                PadDownloadsStatusSection(store: store, check: check)
                PadOfflineWhatSection(store: store)
                PadOfflineWhereSection(
                    store: store, onOpen: { path.append(.area($0.id)) }, onAdd: { isAddingArea = true }
                )
                Section {
                    PadProductDownloadRow(store: store, product: .airports)
                    PadProductDownloadRow(store: store, product: .procedures)
                } header: {
                    PadListHeader(title: "Navigation data")
                } footer: {
                    Text("For the whole US. The FAA publishes it every 28 days, and charts every 56 days.").font(.padNote)
                }
                Section {
                    PadLinkRow(label: "Single files", detail: PadSingleFilesView.summary(of: store)) {
                        path.append(.files)
                    }
                    .padListRow(padded: false)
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
                case .area(let id):
                    if let area = store.subscriptions.offline.areas.first(where: { $0.id == id }) {
                        PadOfflineAreaView(store: store, area: area)
                    }
                case .files: PadSingleFilesView(store: store) { path.append(.chartSet($0)) }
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
            .sheet(isPresented: $isAddingArea) { PadAddAreaSheet(controller: controller, check: check) }
        }
        .padSheet()
    }
}
