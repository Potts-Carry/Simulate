import FlightDeckKit
import Foundation

/// Keeps the clearance desk of each filed plan on this device, so that a clearance survives a
/// relaunch.
///
/// It is not synchronized, for the reason `FilingState` is not: a second device that merged an old
/// copy could show a superseded clearance as the current one. Another device opens an empty desk
/// and asks the service, whose answer is the only one that counts.
@MainActor
struct PadClearanceStore {
    /// What a saved desk belongs to. A refiled plan has a new number at the provider and starts
    /// with an empty desk, because its revisions count from the beginning.
    struct Key: Hashable {
        let owner: String
        let plan: String
        let providerPlan: String
        /// Keeps invented clearances apart from real ones.
        let source: String

        /// Nil for a plan ATC cannot know yet.
        init?(_ record: FlightPlanRecord, source: String) {
            guard case let .filed(meta) = record.filing, !meta.providerPlanId.isEmpty else { return nil }
            owner = record.ownerUserId
            plan = record.id
            providerPlan = meta.providerPlanId
            self.source = source
        }

        fileprivate var text: String {
            // Each part is preceded by its length, so that two different keys never read the same.
            [source, owner, plan, providerPlan].map { "\($0.utf8.count):\($0)" }.joined(separator: "/")
        }
    }

    private static let namespace = "atc_clearance_desk"
    let controller: FlightDeckController

    /// The saved desk, or nil when there is none that this version can use.
    func desk(for key: Key) -> ClearanceDeskState? {
        controller.userLocalStateGet(namespace: Self.namespace, key: key.text)
            .flatMap { try? ClearanceDeskState(json: $0) }
    }

    /// Returns false when the clearance will be lost with the app.
    func save(_ desk: ClearanceDeskState, for key: Key) -> Bool {
        controller.userLocalStatePut(namespace: Self.namespace, key: key.text, data: desk.json)
    }
}
