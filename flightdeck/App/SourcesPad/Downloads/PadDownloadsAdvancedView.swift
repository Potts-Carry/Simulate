import FlightDeckKit
import SwiftUI

/// Settings most pilots never need: the server that is tried first, older data, and a test date.
struct PadDownloadsAdvancedView: View {
    let store: AeroDataPackStore

    private static let gateways: [(label: String, url: String)] = [
        ("Automatic", ""),
        ("Filebase", "https://ipfs.filebase.io/ipfs"),
        ("dweb.link", "https://dweb.link/ipfs"),
        ("ipfs.io", "https://ipfs.io/ipfs"),
    ]

    var body: some View {
        @Bindable var store = store
        PadPage {
            PadSection(
                "Download server",
                note: "Automatic tries every server in turn. "
                    + "Every file is checked in the same way, whichever server it comes from."
            ) {
                PadMenuRow(label: "Try first", selection: $store.customIpfsGatewayBaseUrl) {
                    ForEach(Self.gateways, id: \.url) { Text($0.label).tag($0.url) }
                }
            }
            if !store.legacyChartPacks.isEmpty {
                PadSection("Older chart data", note: "This app no longer uses these charts. The sheets replace them.") {
                    PadValueRow(
                        label: "Sectional charts of the whole US",
                        value: PadDownloadWords.size(store.legacyChartPacks.reduce(Int64(0)) { $0 + $1.sizeBytes })
                    )
                    PadDivider()
                    PadActionRow(title: "Remove older chart data", role: .destructive) {
                        store.removeLegacyChartPacks()
                    }
                }
            }
            PadSection("Test date", note: "Shows whether expired editions are no longer drawn.") {
                PadMenuRow(label: "Treat today as", selection: clock) {
                    Text("Today").tag(ClockChoice.live)
                    Text("13 Nov 2026").tag(ClockChoice.beforeCutover)
                    Text("25 Dec 2026").tag(ClockChoice.afterExpiry)
                }
                if store.referenceUtcOverride != nil {
                    PadDivider()
                    PadStatusLabel(status: .caution, text: "Set this back to Today before you fly").padRow()
                }
            }
        }
        .navigationTitle("Advanced")
        .navigationBarTitleDisplayMode(.inline)
    }

    private enum ClockChoice: Hashable {
        case live, beforeCutover, afterExpiry

        var date: Date? {
            switch self {
            case .live: nil
            case .beforeCutover: AiracCycleGrid.parseIso8601Utc("2026-11-13T12:00:00Z")
            case .afterExpiry: AiracCycleGrid.parseIso8601Utc("2026-12-25T12:00:00Z")
            }
        }
    }

    private var clock: Binding<ClockChoice> {
        Binding {
            switch store.referenceUtcOverride {
            case nil: .live
            case ClockChoice.beforeCutover.date: .beforeCutover
            default: .afterExpiry
            }
        } set: { choice in
            store.setReferenceUtcOverride(choice.date)
        }
    }
}
