import Foundation
import Observation

/// Something the Downloads screen can fetch: a whole product, or one Sectional chart-pack sheet.
public enum AeroDownloadItem: Hashable, Sendable {
    /// A product archive (navigation data, procedures, TAC, IFR enroute).
    case product(AeroDataAuthority)
    /// One member of a chart set, by its key (e.g. `los-angeles` or `dtpp/ne-1`).
    case sheet(String)
    /// The terrain of the pilot's areas, cut out of the published regions.
    case areaTerrain

    private static let productPrefix = "product/"
    private static let areaTerrainKey = "areas/terrain"

    /// Its name among all items.
    var key: String {
        switch self {
        case .product(let authority): Self.productPrefix + authority.rawValue
        case .sheet(let key): key
        case .areaTerrain: Self.areaTerrainKey
        }
    }

    /// The item with this ``key``, or `nil` for a product this app does not know.
    init?(key: String) {
        guard key.hasPrefix(Self.productPrefix) else {
            self = key == Self.areaTerrainKey ? .areaTerrain : .sheet(key)
            return
        }
        guard let authority = AeroDataAuthority(rawValue: String(key.dropFirst(Self.productPrefix.count))) else {
            return nil
        }
        self = .product(authority)
    }
}

/// Where one item's download stands. An item with no phase is idle.
public enum AeroDownloadPhase: Equatable, Sendable {
    /// Waiting for an earlier item in the queue.
    case queued
    /// Transferring; the fraction runs from 0 to 1.
    case downloading(Double)
    /// Checking the SHA-256 and archive header before installing.
    case verifying
    /// The last attempt failed with this message.
    case failed(String)

    /// Whether the item is queued or in progress.
    public var isActive: Bool {
        switch self {
        case .queued, .downloading, .verifying: true
        case .failed: false
        }
    }
}

/// What the user keeps on the device. A subscribed product or sheet is downloaded and kept
/// current: each new edition is fetched ahead of its effective date. Downloading subscribes;
/// removing unsubscribes. Beside these single files there is a choice of products and areas.
@MainActor
@Observable
public final class AeroSubscriptions {
    /// Subscribed products.
    public private(set) var products: Set<AeroDataAuthority>
    /// Subscribed Sectional sheets, by slug.
    public private(set) var sheets: Set<String>
    /// The products and the areas they are kept for.
    public private(set) var offline: OfflineChoice
    /// Items that are on the device only because an area needs them, or needed them. Never one that
    /// is subscribed.
    private(set) var broughtByAreas: Set<AeroDownloadItem>
    /// Flights the pilot took off the device, each by its plan or else by its area. They come back
    /// only when the pilot asks for them.
    private(set) var declinedFlights: [String]
    /// Whether the user's choice has been stored before; `false` on a first launch.
    public private(set) var isStored: Bool

    @ObservationIgnored private let defaults: UserDefaults
    private static let productsKey = "flightdeck.aeroData.subscribedProducts"
    private static let sheetsKey = "flightdeck.aeroData.subscribedSheets"
    private static let offlineKey = "flightdeck.aeroData.offlineChoice"
    private static let broughtKey = "flightdeck.aeroData.broughtByAreas"
    private static let declinedKey = "flightdeck.aeroData.declinedFlights"
    private static let seedVersionKey = "flightdeck.aeroData.subscriptionSeedVersion"

    /// The last migration step applied to these subscriptions; 0 before the first launch.
    public var seedVersion: Int {
        get { defaults.integer(forKey: Self.seedVersionKey) }
        set { defaults.set(newValue, forKey: Self.seedVersionKey) }
    }

    /// Loads the stored subscriptions from `defaults`.
    public init(defaults: UserDefaults = .standard) {
        self.defaults = defaults
        let storedProducts = defaults.stringArray(forKey: Self.productsKey)
        let storedSheets = defaults.stringArray(forKey: Self.sheetsKey)
        products = Set((storedProducts ?? []).compactMap(AeroDataAuthority.init(rawValue:)))
        sheets = Set(storedSheets ?? [])
        isStored = storedProducts != nil || storedSheets != nil
        let storedChoice = defaults.data(forKey: Self.offlineKey)
        let choice = storedChoice.flatMap { try? JSONDecoder().decode(OfflineChoice.self, from: $0) }
        offline = choice ?? OfflineChoice()
        // Without the choice nobody can tell what the files are for, so they count as the user's own.
        let isUnreadable = storedChoice != nil && choice == nil
        let brought = isUnreadable ? [] : defaults.stringArray(forKey: Self.broughtKey) ?? []
        broughtByAreas = Set(brought.compactMap(AeroDownloadItem.init(key:)))
        declinedFlights = defaults.stringArray(forKey: Self.declinedKey) ?? []
    }

    /// Takes note whether the flights called `names` may come to the device by themselves.
    func setDeclined(_ names: [String], _ isDeclined: Bool) {
        var declined = declinedFlights.filter { !names.contains($0) }
        // Plans of long ago are not opened again, so the list need not grow for ever.
        if isDeclined { declined = (declined + names).suffix(100) }
        guard declined != declinedFlights else { return }
        declinedFlights = declined
        defaults.set(declined, forKey: Self.declinedKey)
    }

    /// Stores `choice` as what the user keeps for areas.
    func keep(_ choice: OfflineChoice) {
        offline = choice
        defaults.set(try? JSONEncoder().encode(choice), forKey: Self.offlineKey)
    }

    /// Takes note whether `items` are on the device only for an area.
    func setBroughtByArea(_ items: some Sequence<AeroDownloadItem>, _ isBrought: Bool) {
        let changed = isBrought ? broughtByAreas.union(items) : broughtByAreas.subtracting(items)
        guard changed != broughtByAreas else { return }
        broughtByAreas = changed
        defaults.set(changed.map(\.key).sorted(), forKey: Self.broughtKey)
    }

    /// Whether `item` is subscribed.
    public func contains(_ item: AeroDownloadItem) -> Bool {
        switch item {
        case .product(let authority): products.contains(authority)
        case .sheet(let id): sheets.contains(id)
        case .areaTerrain: false
        }
    }

    /// Subscribes to or unsubscribes from `item`.
    public func set(_ item: AeroDownloadItem, subscribed: Bool) {
        switch item {
        case .product(let authority):
            if subscribed { products.insert(authority) } else { products.remove(authority) }
        case .sheet(let id):
            if subscribed { sheets.insert(id) } else { sheets.remove(id) }
        case .areaTerrain:
            return
        }
        if subscribed { setBroughtByArea([item], false) }
        persist()
    }

    /// Subscribes to every sheet in `ids` at once.
    public func subscribe(sheets ids: some Sequence<String>) {
        let ids = Set(ids)
        sheets.formUnion(ids)
        setBroughtByArea(ids.map(AeroDownloadItem.sheet), false)
        persist()
    }

    /// Unsubscribes from every sheet in `ids` at once.
    func unsubscribe(sheets ids: some Sequence<String>) {
        sheets.subtract(ids)
        persist()
    }

    /// Unsubscribes from every sheet.
    public func unsubscribeAllSheets() {
        sheets.removeAll()
        persist()
    }

    private func persist() {
        defaults.set(products.map(\.rawValue).sorted(), forKey: Self.productsKey)
        defaults.set(sheets.sorted(), forKey: Self.sheetsKey)
        isStored = true
    }
}
