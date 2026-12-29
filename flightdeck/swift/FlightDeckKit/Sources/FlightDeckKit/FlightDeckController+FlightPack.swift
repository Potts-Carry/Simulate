import Foundation

/// How old the notices for a flight are that are on the device.
public struct FlightNotices: Equatable, Sendable {
    /// When its NOTAMs were last confirmed: those along the route and at each airport, whichever was
    /// longest ago. `nil` while one of them was never received.
    public let notamsAsOfUtcS: Int64?
    /// When the flight restrictions were last read.
    public let restrictionsAsOfUtcS: Int64?

    /// The older of the two, or `nil` while one is missing.
    public var asOfUtcS: Int64? {
        guard let notamsAsOfUtcS, let restrictionsAsOfUtcS else { return nil }
        return min(notamsAsOfUtcS, restrictionsAsOfUtcS)
    }
}

/// Everything the files of a flight depend on. As long as it stays the same, so does the ``FlightPack``.
public struct FlightPackInputs: Equatable, Sendable {
    let id: String
    let place: OfflinePlace
    let products: Set<OfflineProduct>
    let hasLists: Bool
    let catalog: UInt64
    let packs: UInt64
    let installed: [ChartSet: UInt64]
}

/// What decides whether the planned flight comes to the device without being asked for.
public struct FlightPackOccasion: Equatable, Sendable {
    let plan: String
    let id: String
    let place: OfflinePlace
    let products: Set<OfflineProduct>
    let hasLists: Bool
    let connection: AeroNetwork?
}

/// The planned flight with all it needs on the device.
extension FlightDeckController {
    /// What ``flightPack`` depends on now; `nil` without a route.
    public var flightPackInputs: FlightPackInputs? {
        guard let area = plannedFlightArea else { return nil }
        let store = dataPackStore
        return FlightPackInputs(
            id: area.id, place: area.place, products: store.subscriptions.offline.products,
            hasLists: store.hasPublishedLists, catalog: store.catalogRevision, packs: store.storeRevision,
            installed: store.chartSetRevisions
        )
    }

    /// How the files for the planned flight stand; `nil` without a route, or without the lists of
    /// published files.
    public var flightPack: FlightPack? { plannedFlightArea.flatMap(dataPackStore.pack) }

    /// The planned flight in the list of areas that are kept, if it is there with this route and
    /// these alternates.
    public var keptFlightArea: OfflineArea? {
        guard let area = plannedFlightArea else { return nil }
        return dataPackStore.subscriptions.offline.areas.first { $0.id == area.id && $0.place == area.place }
    }

    /// How much has to be fetched until nothing of `pack` is missing.
    public func bytesToFetch(for pack: FlightPack) async throws -> Int64 {
        try await dataPackStore.bytesToFetch(for: pack, plan: flightPackPlanId)
    }

    /// Keeps the planned flight on the device, and fetches over any connection what it lacks:
    /// everything, or only `product`. Returns `false` when it changed nothing for want of an answer
    /// from the publisher.
    public func keepFlightPack(only product: OfflineProduct? = nil) async -> Bool {
        guard let area = plannedFlightArea else { return false }
        return await dataPackStore.keepPack(area, for: flightPackPlanId, only: product)
    }

    /// The planned flight as something to keep without being asked; `nil` for the route to try things out
    /// on, when the flight is over or not saved as a plan, and in the air, where the pilot needs what is
    /// on the device.
    public var flightPackOccasion: FlightPackOccasion? {
        guard startingPlan == .lastUsed, !isOwnshipAirborne, let record = authoritativePlanRecord, !record.isFlightOver,
              let area = plannedFlightArea,
              area.untilS != nil || planRequests[.active]?.departureUnix == nil else { return nil }
        let store = dataPackStore
        return FlightPackOccasion(
            plan: record.id, id: area.id, place: area.place, products: store.subscriptions.offline.products,
            hasLists: store.hasPublishedLists, connection: store.connection
        )
    }

    /// Whether the planned flight comes to the device by itself over a connection that costs nothing.
    public var isFlightPackAutomatic: Bool {
        guard let occasion = flightPackOccasion, !occasion.products.isEmpty, let area = plannedFlightArea else { return false }
        return dataPackStore.mayComeByItself(area, for: occasion.plan)
    }

    /// Keeps the planned flight without being asked, once nothing about it has changed for `wait`. To be
    /// started again with every new ``flightPackOccasion``.
    public func keepFlightPackByItself(after wait: Duration = .seconds(5)) async {
        do { try await Task.sleep(for: wait) } catch { return }
        guard let occasion = flightPackOccasion, var area = plannedFlightArea else { return }
        if area.untilS == nil, keptFlightArea == nil || keptFlightArea?.untilS != nil {
            // A plan without a time is reckoned as leaving now. Its data stays for as long as the plan
            // is looked at every other day, and not for good, since nobody asked for that.
            area.untilS = dataPackStore.realClock().addingTimeInterval(Self.flightAreaTail).timeIntervalSince1970
        }
        guard await dataPackStore.keepPackByItself(area, for: occasion.plan) else { return }
        await refreshFlightNotices()
    }

    /// Asks for the notices of the planned flight, also while the map shows none.
    public func refreshFlightNotices() async { await runNoticeSyncCycle(online: true, isForFlight: true) }

    /// The route has a plan as soon as it has two places. Until then all routes count as one.
    private var flightPackPlanId: String { authoritativePlanRecord?.id ?? "unsaved" }
}
