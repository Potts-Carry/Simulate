import Foundation

/// What a planned flight has on the device, and what it lacks. It is about files; how old weather and
/// notices are is told by ``FlightPlanningModel/holdings`` and ``FlightDeckController/plannedFlightNotices``.
public struct FlightPack: Equatable, Sendable {
    /// How the files of one product stand.
    public enum Files: Equatable, Sendable {
        /// Nobody publishes it there.
        case unpublished
        case here
        /// Names of the files that are not here, where they have one, and the size of those that come whole.
        case missing(names: [String], bytes: Int64)
    }

    /// One product that is switched on.
    public struct Part: Equatable, Sendable, Identifiable {
        public let product: OfflineProduct
        public let files: Files
        public var id: OfflineProduct { product }

        public var isMissing: Bool { if case .missing = files { true } else { false } }
    }

    /// The route with its alternates.
    public let area: OfflineArea
    /// The products, in the order to show them.
    public let parts: [Part]
    /// Navigation data that is not here in an edition for today, although one is published.
    public let missingNavigation: [AeroDataAuthority]

    /// Whether nothing is missing that somebody publishes.
    public var isComplete: Bool { missingNavigation.isEmpty && !parts.contains(where: \.isMissing) }
}

extension OfflineArea {
    /// Whether `other` is the same flight: the same route and alternates, at about the same time. Winds
    /// move an arrival by minutes, and the days that data stays after a flight are enough for that.
    func isSameFlight(as other: OfflineArea) -> Bool {
        guard id == other.id, place == other.place else { return false }
        switch (untilS, other.untilS) {
        case (nil, nil): return true
        case (let one?, let two?): return abs(one - two) < 86_400
        default: return false
        }
    }
}

extension OfflineChoice {
    /// The choice with `area` as that of `plan`. It takes the place of the one this plan had before its
    /// route changed. An area the pilot added by hand stays the pilot's own, and never ends sooner than it did.
    /// A flight the pilot asked for once counts as asked for, also with another route.
    func packing(_ area: OfflineArea, for plan: String, isAsked: Bool = true) -> OfflineChoice {
        let isReplaced = { (other: OfflineArea) in other.id == area.id || other.planId == plan }
        var area = area
        let cameByItself = !isAsked && areas.filter(isReplaced).allSatisfy { $0.cameByItself == true }
        if let known = areas.first(where: { $0.id == area.id }) {
            let isOwn = known.planId == nil
            if known.isSameFlight(as: area) {
                area = known
            } else if isOwn {
                area.untilS = known.untilS.flatMap { end in area.untilS.map { max(end, $0) } }
            }
            area.planId = isOwn ? nil : plan
        } else {
            area.planId = plan
        }
        area.cameByItself = cameByItself ? true : nil
        var choice = self
        let position = areas.firstIndex(where: isReplaced) ?? areas.endIndex
        choice.areas.removeAll(where: isReplaced)
        choice.areas.insert(area, at: position)
        return choice
    }

    /// The choice in which flights of other plans than `plan` end at `date`, if they came by themselves
    /// and have no time. Else they would stay for good, though nobody asked for them.
    func endingFlights(otherThan plan: String, at date: Date) -> OfflineChoice {
        var choice = self
        for index in areas.indices where areas[index].cameByItself == true && areas[index].planId != plan {
            choice.areas[index].untilS = areas[index].untilS ?? date.timeIntervalSince1970
        }
        return choice
    }
}

extension OfflineArea {
    /// How the flight of `plan` is known again once the pilot took it off the device. A plan can get
    /// quite another route, so its two ends belong to it; what lies between them does not.
    func flightName(in plan: String) -> String {
        guard case .route(let places, _) = place, let start = places.first, let end = places.last else { return plan }
        return "\(plan) \(start) \(end)"
    }
}

extension AeroDataPackStore {
    /// Airports, airspace, procedures and airways, which are kept for the whole country.
    static let navigationData = nasrBundleAuthorities + [.faaCifp]

    /// Whether there is no connection at all, as far as is known.
    public var isOffline: Bool { connection?.isReachable == false }

    /// How the files for `area` stand, whether it is in the list of areas or not; `nil` as long as the
    /// lists of published files are not here. Asks for nothing from outside.
    public func pack(for area: OfflineArea) -> FlightPack? {
        guard hasPublishedLists else { return nil }
        let products = subscriptions.offline.products
        let plan = offlinePlan(for: OfflineChoice(products: products, areas: [area]))
        let reports = plan.areas.first { $0.id == area.id }?.products ?? []
        let missing = Dictionary(grouping: plan.files.filter { !$0.installed && $0.whole }, by: \.product)
        let parts = OfflineProduct.allCases.filter(products.contains).map { product -> FlightPack.Part in
            guard let report = reports.first(where: { $0.product == product }), !report.keys.isEmpty else {
                return FlightPack.Part(product: product, files: .unpublished)
            }
            let isHere = product == .terrain ? hasTerrain(of: area) : report.missingBytes == 0
            let names = (missing[product] ?? []).compactMap { title(ofFile: $0.key) }.sorted()
            return FlightPack.Part(product: product, files: isHere ? .here : .missing(names: names, bytes: report.missingBytes))
        }
        return FlightPack(
            area: area, parts: parts,
            missingNavigation: Self.navigationData.filter {
                !validity(for: $0).isValidForUse && !availableCycles(for: $0).isEmpty
            }
        )
    }

    private func title(ofFile key: String) -> String? {
        guard case .sheet(let key) = AeroDownloadItem(key: key), let set = ChartSet.all.first(where: { $0.ownsKey(key) }) else {
            return nil
        }
        let id = set.memberId(ofKey: key)
        return (currentSheet(id: id, in: set) ?? upcomingSheet(id: id, in: set))?.title
    }

    /// How much has to be fetched until nothing of `pack` is missing. Terrain is made for all areas at
    /// once, so what other areas lack of it counts too.
    public func bytesToFetch(for pack: FlightPack, plan: String) async throws -> Int64 {
        let charts = pack.parts.reduce(Int64(0)) { sum, part in
            guard case .missing(_, let bytes) = part.files, part.product != .terrain else { return sum }
            return sum + bytes
        }
        let navigation = pack.missingNavigation.reduce(Int64(0)) { $0 + (availableCycles(for: $1).first?.bytes ?? 0) }
        let isTerrainMissing = pack.parts.contains { $0.product == .terrain && $0.isMissing }
        guard isTerrainMissing else { return charts + navigation }
        return try await charts + navigation + terrainToFetch(for: subscriptions.offline.packing(pack.area, for: plan))
    }

    /// Keeps `area` as that of `plan`, and fetches over any connection what it lacks: everything, or
    /// only `product`. The rest then comes as new editions do.
    ///
    /// Returns `false` when it changed nothing, because the files of the route planned before would go
    /// and nobody can say that others will come: those files are then all the pilot has.
    @discardableResult
    public func keepPack(_ area: OfflineArea, for plan: String, only product: OfflineProduct? = nil) async -> Bool {
        guard !isOffline else { return false }
        if takesAway(subscriptions.offline.packing(area, for: plan)), await !publisherAnswers() { return false }
        subscriptions.setDeclined([area.flightName(in: plan), area.id], false)
        keep(subscriptions.offline.packing(area, for: plan), isAsked: false)
        fetchForAreas(area, only: product)
        guard product == nil else { return true }
        let missing = Self.navigationData.filter { !validity(for: $0).isValidForUse }
        if !missing.isEmpty { downloadProductBundle(missing) }
        return true
    }

    /// Keeps `area` as that of `plan` without being asked: over a connection that costs nothing, when
    /// there is room for all of it, and unless the pilot took this flight off the device. Returns
    /// whether it is kept.
    func keepPackByItself(_ area: OfflineArea, for plan: String) async -> Bool {
        guard isConnectionFree, mayComeByItself(area, for: plan), let pack = pack(for: area),
              pack.parts.contains(where: { $0.files != .unpublished }) else { return false }
        guard choice(planning: area, for: plan) != subscriptions.offline else { return true }
        guard let bytes = try? await bytesToFetch(for: pack, plan: plan), freeSpace.map({ bytes <= $0 }) ?? true,
              await publisherAnswers(), isConnectionFree, mayComeByItself(area, for: plan), !Task.isCancelled
        else { return false }
        keep(choice(planning: area, for: plan), isAsked: false)
        return true
    }

    /// Notes for how long the flights that are kept are needed, now that `area` is the planned one. That
    /// has no end while its plan is open and has no time, else it is needed until after the flight. This
    /// takes no connection, and must not wait for one, since what has ended is deleted over any.
    func noteNeed(of area: OfflineArea, for plan: String) {
        let now = subscriptions.offline
        let isKept = now.areas.contains { $0.id == area.id && $0.place == area.place }
        let choice = isKept ? choice(planning: area, for: plan) : endingOtherFlights(than: plan, in: now)
        if !takesAway(choice) { keep(choice, isAsked: false) }
    }

    /// The choice with `area` as the flight that is planned now, without being asked for.
    private func choice(planning area: OfflineArea, for plan: String) -> OfflineChoice {
        endingOtherFlights(than: plan, in: subscriptions.offline.packing(area, for: plan, isAsked: false))
    }

    private func endingOtherFlights(than plan: String, in choice: OfflineChoice) -> OfflineChoice {
        choice.endingFlights(otherThan: plan, at: realClock().addingTimeInterval(FlightDeckController.flightAreaTail))
    }

    /// Whether the flight of `area` is not one that the pilot took off the device.
    func mayComeByItself(_ area: OfflineArea, for plan: String) -> Bool {
        !subscriptions.declinedFlights.contains { $0 == area.flightName(in: plan) || $0 == area.id }
    }

    /// Takes `area` off the device, as the pilot wants. A flight does not come back by itself then.
    public func removeArea(_ area: OfflineArea) {
        subscriptions.setDeclined([area.planId.map(area.flightName) ?? area.id], true)
        var choice = subscriptions.offline
        choice.areas.removeAll { $0.id == area.id }
        keep(choice, isAsked: false)
    }

    private var isConnectionFree: Bool { connection.map { $0.isReachable && !$0.isMetered } ?? false }

    /// Whether a place that is kept now is missing in `choice`.
    private func takesAway(_ choice: OfflineChoice) -> Bool {
        subscriptions.offline.areas.contains { old in !choice.areas.contains { $0.id == old.id && $0.place == old.place } }
    }

    /// Asks the publisher now. The Wi-Fi of a receiver in the cockpit looks like any other to the
    /// system, but leads nowhere.
    private func publisherAnswers() async -> Bool {
        let before = lastCatalogCheckUtc
        await refreshRemoteCatalog(primaryUrl: listUrls.primary, fallbackUrl: listUrls.fallback)
        return lastCatalogCheckUtc != before
    }
}
