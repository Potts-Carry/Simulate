import FlightDeckKit
import SwiftUI

/// What the chosen area costs, and the button that adds it.
struct PadAddAreaBar: View {
    let store: AeroDataPackStore
    let area: OfflineArea
    /// The list of published files is on its way, and with it the size can change.
    let isListLoading: Bool
    let onAdded: () -> Void

    private struct Question: Equatable {
        let area: OfflineArea
        let isListLoading: Bool
        let products: Set<OfflineProduct>
    }

    private enum Answer {
        case asking, unknown
        case known(OfflineAreaCost)
    }

    @State private var answer = Answer.asking

    var body: some View {
        VStack(spacing: 0) {
            PadDivider(inset: 0)
            HStack(spacing: PadStyle.Space.medium) {
                PadRowLabel(text: area.title, detail: detail, status: status)
                Spacer(minLength: PadStyle.Space.medium)
                Button(action: add) { Text(buttonTitle).monospacedDigit() }
                    .buttonStyle(.borderedProminent)
            }
            .padding(.horizontal, PadStyle.Space.large)
            .padding(.vertical, PadStyle.Space.medium)
        }
        .background { Rectangle().fill(Color.padCard).ignoresSafeArea() }
        .task(id: Question(area: area, isListLoading: isListLoading, products: store.subscriptions.offline.products)) {
            answer = .asking
            guard !isListLoading else { return }
            guard store.hasPublishedLists, let cost = try? await store.cost(of: area) else {
                if !Task.isCancelled { answer = .unknown }
                return
            }
            if !Task.isCancelled { answer = .known(cost) }
        }
    }

    private var buttonTitle: String {
        guard case .known(let cost) = answer, cost.bytes > 0 else { return "Add" }
        return "Add, \(PadDownloadWords.size(cost.bytes))"
    }

    private var status: PadStatus? {
        guard case .known(let cost) = answer, cost.roomThatIsTooLittle != nil else { return nil }
        return .caution
    }

    private var detail: String {
        let products = store.subscriptions.offline.products
        guard !products.isEmpty else { return "Nothing is switched on yet, so nothing is downloaded." }
        switch answer {
        case .asking: return "Working out the size"
        case .unknown: return "The size is not known without a connection. It downloads on Wi-Fi."
        case .known(let cost):
            if let room = cost.roomThatIsTooLittle {
                return "Only \(PadDownloadWords.room(room)) free on this \(PadDevice.name)"
            }
            if cost.unavailable.count == products.count { return PadOfflineWords.gapsAlone }
            let gaps = PadOfflineWords.missingProducts(
                cost.unavailable, available: products.filter { !cost.unavailable.contains($0) }
            )
            if let gaps { return "\(gaps)." }
            return cost.bytes > 0 ? "Counts only what is not here yet" : "Everything it needs is here already"
        }
    }

    private func add() {
        var choice = store.subscriptions.offline
        choice.areas.removeAll { $0.id == area.id }
        choice.areas.append(area)
        // Only a size that was shown is agreed to; without one it waits for Wi-Fi.
        if case .known = answer { store.keep(choice, isAsked: true) } else { store.keep(choice, isAsked: false) }
        onAdded()
    }
}
