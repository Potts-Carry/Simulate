import FlightDeckKit
import SwiftUI

/// Kinds of data to keep, for every area alike.
struct PadOfflineWhatSection: View {
    let store: AeroDataPackStore

    /// The product whose files go once the pilot agrees.
    @State private var leaving: OfflineProduct?

    var body: some View {
        Section {
            ForEach(OfflineProduct.allCases, id: \.self) { product in
                PadSwitchRow(label: product.title, detail: detail(product), isOn: isKept(product))
                    .padListRow(padded: false)
            }
        } header: {
            PadListHeader(title: "What")
        }
        .alert(
            "Remove \(leaving?.noun ?? "") from this \(PadDevice.name)?",
            isPresented: Binding { leaving != nil } set: { if !$0 { leaving = nil } }, presenting: leaving
        ) { product in
            Button("Remove", role: .destructive) { store.stopKeeping(product) }
            Button("Cancel", role: .cancel) {}
        } message: { product in
            Text(consequence(product))
        }
    }

    /// Files that come for the whole country, whatever the areas are.
    private func detail(_ product: OfflineProduct) -> String? {
        let whole: (name: String, authorities: [AeroDataAuthority])? = switch product {
        case .terminalCharts: ("Whole US", [.faaVfrTerminal])
        case .ifrCharts: ("Low and high altitude, whole US", [.faaIfrLow, .faaIfrHigh])
        case .vfrCharts, .plates, .terrain: nil
        }
        guard let whole else { return nil }
        let bytes = whole.authorities.compactMap { store.availableCycles(for: $0).first?.bytes }.reduce(0, +)
        return bytes > 0 ? "\(whole.name), \(PadDownloadWords.size(bytes))" : whole.name
    }

    private func isKept(_ product: OfflineProduct) -> Binding<Bool> {
        Binding {
            store.subscriptions.offline.products.contains(product)
        } set: { isOn in
            var choice = store.subscriptions.offline
            if isOn {
                choice.products.insert(product)
            } else if store.bytesHere(of: product) > 0 || !store.ownFiles(of: product).isEmpty {
                leaving = product
                return
            } else {
                choice.products.remove(product)
            }
            // No size is shown here, so over a metered connection it waits for “Update”.
            store.keep(choice, isAsked: false)
        }
    }

    private func consequence(_ product: OfflineProduct) -> String {
        let own = store.ownFiles(of: product).count
        let bytes = store.bytesHere(of: product)
        let parts = [
            bytes > 0 ? "This frees \(PadDownloadWords.size(bytes))." : nil,
            own > 0 ? "The \(own == 1 ? "file" : "\(own) files") you chose one by one also \(own == 1 ? "goes" : "go")." : nil,
            "You can download everything again at any time.",
        ]
        return parts.compactMap { $0 }.joined(separator: " ")
    }
}
