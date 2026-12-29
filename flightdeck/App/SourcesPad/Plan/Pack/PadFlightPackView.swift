import FlightDeckKit
import SwiftUI

/// Everything the planned flight needs without a connection: what is here, what is not, and one
/// button that gets the rest.
struct PadFlightPackView: View {
    let controller: FlightDeckController
    let onSignIn: () -> Void

    @State private var reading: PadFlightPackReading?
    /// What is still to be fetched, once that is known.
    @State private var bytes: Int64?
    @State private var isAskingForNotices = false
    /// Whether the last tap changed nothing because the publisher did not answer.
    @State private var hasNoAnswer = false

    private var store: AeroDataPackStore { controller.dataPackStore }

    var body: some View {
        let kept = controller.keptFlightArea
        let state = kept.map { store.status(of: $0) }
        List {
            Section {
                HStack(spacing: PadStyle.Space.medium) {
                    PadFlightPackHeadlineLabel(headline: PadFlightPackHeadline(reading, of: controller))
                    Spacer(minLength: PadStyle.Space.medium)
                    if let kept, let state, state.isRunning {
                        PadOfflineAreaControl(store: store, area: kept, status: state)
                    }
                }
                .padListRow()
            }
            Section {
                ForEach(reading?.pack?.parts ?? []) { part in
                    PadPackFilesRow(part: part, kept: kept, store: store) { get(part.product) }
                }
                PadPackNavigationRow(store: store, product: .airports)
                PadPackNavigationRow(store: store, product: .procedures)
                PadPackWeatherRow(controller: controller)
                PadPackNoticesRow(notices: reading?.notices, isAsking: isAskingForNotices, ask: askForNotices, onSignIn: onSignIn)
            } header: {
                PadListHeader(title: "For this flight")
            }
            if state?.isRunning != true { action }
        }
        .padList()
        .navigationTitle(controller.plannedFlightArea?.title ?? "No route")
        .navigationBarTitleDisplayMode(.inline)
        .padFlightPackReading($reading, of: controller)
        .onChange(of: store.connection) { hasNoAnswer = false }
        .task(id: reading?.pack) {
            bytes = nil
            guard let pack = reading?.pack else { return }
            let answer = try? await controller.bytesToFetch(for: pack)
            if !Task.isCancelled { bytes = answer }
        }
    }

    private var action: some View {
        Section {
            if let room = store.freeSpace, let bytes, bytes > room {
                PadStatusLabel(status: .caution, text: "Only \(PadDownloadWords.room(room)) free on this \(PadDevice.name)")
                    .padListRow()
            }
            let isComplete = reading?.pack?.isComplete == true
            Button(action: getEverything) {
                Text(isComplete ? "Refresh weather and NOTAMs" : title)
                    .monospacedDigit()
                    .frame(maxWidth: .infinity, minHeight: PadStyle.target)
            }
            .padButton(isFirst: !isComplete)
            .disabled(store.isOffline || controller.plannedFlightArea == nil)
            .listRowInsets(EdgeInsets())
            .listRowBackground(Color.clear)
        } footer: {
            Text(note).font(.padNote)
        }
    }

    private var title: String {
        guard let bytes, bytes > 0 else { return "Get everything" }
        return "Get everything, \(PadDownloadWords.size(bytes))"
    }

    private var note: String {
        if store.isOffline { return "There is no connection now. What is here stays here." }
        if hasNoAnswer { return "The server does not answer. What is here stays here." }
        if controller.isFlightPackAutomatic {
            return "On Wi-Fi this flight comes by itself, at the latest a minute after its last change. Weather and NOTAMs always show their time."
        }
        return "A changed route or alternate is checked again at once. Weather and NOTAMs always show their time."
    }

    private func getEverything() {
        get(nil)
        askForNotices()
        Task { await controller.refreshPlan(forceWeather: true) }
    }

    /// Fetches `product`, or everything.
    private func get(_ product: OfflineProduct?) {
        hasNoAnswer = false
        Task { hasNoAnswer = await !controller.keepFlightPack(only: product) }
    }

    private func askForNotices() {
        guard !isAskingForNotices else { return }
        isAskingForNotices = true
        Task {
            await controller.refreshFlightNotices()
            isAskingForNotices = false
        }
    }
}

private extension OfflineAreaStatus {
    var isRunning: Bool { if case .running = state { true } else { false } }
}
