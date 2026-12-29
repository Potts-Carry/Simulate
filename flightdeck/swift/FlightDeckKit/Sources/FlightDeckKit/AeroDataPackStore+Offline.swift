import Foundation

/// Keeping products for areas: which files that means, fetching them, and clearing them away once
/// nothing asks for them. ``AeroSubscriptions`` holds the choice, `flightdeck-map` the rule.
extension AeroDataPackStore {
    /// A plan and everything it depends on. It is worked out again when one of these changes.
    struct OfflineState {
        struct Inputs: Equatable {
            let choice: OfflineChoice
            let ended: [String]
            let sheets: Set<String>
            let products: Set<AeroDataAuthority>
            let brought: Set<AeroDownloadItem>
            let catalog: UInt64
            let packs: UInt64
            let installed: [ChartSet: UInt64]
        }
        let inputs: Inputs
        let plan: OfflinePlan
        /// What the areas need whole.
        let items: Set<AeroDownloadItem>
    }

    static let areaProducts: [(AeroDataAuthority, OfflineProduct)] = [
        (.faaVfrTerminal, .terminalCharts), (.faaIfrLow, .ifrCharts), (.faaIfrHigh, .ifrCharts),
    ]
    static let areaSets: [(ChartSet, OfflineProduct)] = [
        (.sectional, .vfrCharts), (.dtppVolumes, .plates), (.terrainGlobal, .terrain), (.terrainRegions, .terrain),
    ]

    /// The files of the pilot's choice.
    public var offlinePlan: OfflinePlan { offlineState?.plan ?? .nothing }

    private var itemsForAreas: Set<AeroDownloadItem> { offlineState?.items ?? [] }

    private var offlineState: OfflineState? {
        let choice = subscriptions.offline
        guard !choice.areas.isEmpty || !subscriptions.broughtByAreas.isEmpty else { return nil }
        let now = realClock()
        let inputs = OfflineState.Inputs(
            choice: choice, ended: choice.areas.filter { $0.hasEnded(at: now) }.map(\.id),
            sheets: subscriptions.sheets, products: subscriptions.products, brought: subscriptions.broughtByAreas,
            catalog: catalogRevision, packs: storeRevision, installed: chartSetRevisions
        )
        if let known = offlineStateCache, known.inputs == inputs { return known }
        let plan = offlinePlan(for: choice)
        let items = plan.files.filter { $0.whole && !$0.areas.isEmpty }.compactMap { AeroDownloadItem(key: $0.key) }
        let state = OfflineState(inputs: inputs, plan: plan, items: Set(items))
        offlineStateCache = state
        return state
    }

    /// The files another choice would need, for example with an area that is about to be added.
    public func offlinePlan(for choice: OfflineChoice) -> OfflinePlan {
        let kept = subscriptions.products.map { AeroDownloadItem.product($0).key }
        return OfflinePlan(
            choice: choice, kept: subscriptions.sheets.union(kept), published: publishedForAreas, now: realClock()
        ) ?? .nothing
    }

    private var publishedForAreas: [OfflinePlan.Published] {
        let sheets = Self.areaSets.flatMap { set, product in
            listedSheetIds(in: set).compactMap { id -> OfflinePlan.Published? in
                guard let sheet = currentSheet(id: id, in: set) ?? upcomingSheet(id: id, in: set) else { return nil }
                return OfflinePlan.Published(
                    key: sheet.key, product: product, bytes: sheet.bytes,
                    boxes: sheet.coverage ?? [sheet.bounds].compactMap { $0 }, states: sheet.states,
                    installed: isSheetInstalled(sheet),
                    cameWithArea: subscriptions.broughtByAreas.contains(.sheet(sheet.key))
                )
            }
        }
        let products = Self.areaProducts.compactMap { authority, product -> OfflinePlan.Published? in
            guard let entry = availableCycles(for: authority).first else { return nil }
            let item = AeroDownloadItem.product(authority)
            return OfflinePlan.Published(
                key: item.key, product: product, bytes: entry.bytes, boxes: [entry.bounds].compactMap { $0 }, states: [],
                installed: validity(for: authority).isValidForUse,
                cameWithArea: subscriptions.broughtByAreas.contains(item)
            )
        }
        return sheets + products
    }

    /// Whether `item` is kept up to date: the pilot chose it, or an area needs all of it.
    public func isWanted(_ item: AeroDownloadItem) -> Bool {
        subscriptions.contains(item) || itemsForAreas.contains(item)
    }

    /// Products that are kept up to date.
    public var wantedProducts: Set<AeroDataAuthority> {
        itemsForAreas.reduce(into: subscriptions.products) { all, item in
            if case .product(let authority) = item { all.insert(authority) }
        }
    }

    /// Keys of the chart-set members that are kept up to date.
    var wantedSheets: Set<String> {
        itemsForAreas.reduce(into: subscriptions.sheets) { all, item in
            if case .sheet(let key) = item { all.insert(key) }
        }
    }

    /// Whether anything at all is kept.
    public var isAnythingWanted: Bool {
        !subscriptions.products.isEmpty || !subscriptions.sheets.isEmpty || !itemsForAreas.isEmpty
    }

    /// The kinds of data the pilot has chosen file by file so far, or what most flights need.
    var productsChosenSoFar: Set<OfflineProduct> {
        let sets = Self.areaSets.filter { subscriptions.sheets.contains(where: $0.0.ownsKey) }.map(\.1)
        let products = Self.areaProducts.filter { subscriptions.products.contains($0.0) }.map(\.1)
        return sets.isEmpty && products.isEmpty ? [.vfrCharts, .plates, .terrain] : Set(sets + products)
    }

    /// Changes what is kept. What nothing asks for any more goes, and what is missing comes as new
    /// editions do.
    public func keep(_ choice: OfflineChoice) {
        guard choice != subscriptions.offline else { return }
        subscriptions.keep(choice)
        dropUnwantedDownloads()
        dropOutdatedAreaTerrain()
        removeWhatNothingAsksFor()
        if let connection, connection.isReachable { fetchWhatIsDue(isMetered: connection.isMetered) }
    }

    /// Adds `area`, or puts it in the place of the one with its id. When the pilot has seen its
    /// ``cost(of:)``, its files come over any connection. The files that other areas lack were not
    /// part of that, and still wait for one that costs nothing.
    public func add(_ area: OfflineArea, isCostAccepted: Bool) {
        var choice = subscriptions.offline
        choice.areas.removeAll { $0.id == area.id }
        choice.areas.append(area)
        keep(choice)
        if isCostAccepted { fetchForAreas(area) }
    }

    /// Fetches what the areas still lack for today, over any connection: all of them, or only `area`,
    /// and of it all products or only `product`.
    public func fetchForAreas(_ area: OfflineArea? = nil, only product: OfflineProduct? = nil) {
        let files = offlinePlan.files.filter {
            !$0.installed && (area == nil || $0.areas.contains(area?.id ?? "")) && (product == nil || $0.product == product)
        }
        let items = Set(files.compactMap { AeroDownloadItem(key: $0.key) }).intersection(itemsForAreas)
        ask(for: items)
        enqueueProductSync(Set(AeroDataAuthority.allCases.filter { items.contains(.product($0)) }))
        let now = effectiveReferenceUtc
        startSheetQueue(for: wantedSheetsMissing().filter { items.contains(.sheet($0.key)) && $0.isEffective(at: now) })
        if files.contains(where: { $0.product == .terrain }) { askForAreaTerrain() }
    }

    /// Deletes files that came with an area and that nothing asks for any more. Without the lists
    /// of today nothing goes, so a device that starts without a connection keeps all it has.
    func removeWhatNothingAsksFor() {
        guard lastCatalogCheckUtc != nil else { return }
        let unneeded = Set(offlinePlan.unneeded.compactMap(AeroDownloadItem.init(key:)))
        for case .product(let authority) in unneeded { removeOrOffloadPack(for: authority) }
        for set in ChartSet.all {
            deleteSheets(ids: unneeded.compactMap { item in
                guard case .sheet(let key) = item, set.ownsKey(key) else { return nil }
                return set.memberId(ofKey: key)
            }, in: set)
        }
        subscriptions.setBroughtByArea(unneeded, false)
        removeUnneededAreaTerrain()
        dropEndedAreas()
    }

    /// Takes areas off the list whose time is over. Their files are gone by now.
    private func dropEndedAreas() {
        var choice = subscriptions.offline
        choice.areas.removeAll { $0.hasEnded(at: realClock()) }
        if choice != subscriptions.offline { subscriptions.keep(choice) }
    }

    /// Takes note that `item` comes to the device for an area only.
    func noteArrival(of item: AeroDownloadItem, isHereAlready: Bool) {
        // An edition that is here already is the pilot's own, or is noted.
        guard !isHereAlready, !subscriptions.contains(item) else { return }
        subscriptions.setBroughtByArea([item], true)
    }

    /// Leaves to the areas what they need of `items`, which the pilot keeps no longer, and returns
    /// the others.
    func handToAreas(_ items: [AeroDownloadItem]) -> [AeroDownloadItem] {
        let needed = itemsForAreas
        subscriptions.setBroughtByArea(items.filter(needed.contains), true)
        let left = items.filter { !needed.contains($0) }
        subscriptions.setBroughtByArea(left, false)
        return left
    }
}
