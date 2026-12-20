import Foundation

private actor BasemapPrefetchCoordinator {
    static let shared = BasemapPrefetchCoordinator()
    private var lastCellKey: String?
    private var inFlight = false

    func prefetchIfNeeded(latDeg: Double, lonDeg: Double, proxy: AeroChartTileProxy) async {
        guard latDeg.isFinite, lonDeg.isFinite, proxy.isNetworkReachable, !inFlight else { return }
        let cellLat = Int((latDeg * 4.0).rounded())
        let cellLon = Int((lonDeg * 4.0).rounded())
        let key = "\(cellLat):\(cellLon)"
        guard key != lastCellKey else { return }
        inFlight = true
        lastCellKey = key
        defer { inFlight = false }
        _ = await proxy.precacheBasemapRegion(
            minLat: latDeg - 0.5,
            maxLat: latDeg + 0.5,
            minLon: lonDeg - 0.5,
            maxLon: lonDeg + 0.5,
            zooms: [6, 7, 8, 9]
        )
    }
}

extension FlightDeckController {
    /// Prefetches `z6..z9` OpenMapTiles water/coastline vector tiles in a `±0.5°` corridor around
    /// the current ownship position into durable SSD cache (debounced per `0.25°` cell).
    public func prefetchNearbyBasemapWaterIfNeeded() {
        let own = latestFrame?.ownship
        guard let lat = own?.latitudeDeg, let lon = own?.longitudeDeg,
              lat.isFinite, lon.isFinite else { return }
        let proxy = AeroChartTileProxy.shared
        Task.detached(priority: .utility) {
            await BasemapPrefetchCoordinator.shared.prefetchIfNeeded(latDeg: lat, lonDeg: lon, proxy: proxy)
        }
    }
}
