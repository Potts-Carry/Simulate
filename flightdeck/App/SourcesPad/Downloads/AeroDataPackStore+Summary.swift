import FlightDeckKit
import Foundation

/// Totals over everything that is kept on this iPad.
extension AeroDataPackStore {
    /// Whether an edition is here that is in effect, or will be next.
    func holdsCurrentEdition(of authority: AeroDataAuthority) -> Bool {
        switch validity(for: authority) {
        case .valid, .notYetEffective: true
        case .expiredInvalid, .notDownloaded: false
        }
    }

    /// Downloads the pilot keeps whose edition in effect is not here. Parts of one product count once.
    var missingDownloads: Int {
        let airports = PadDownloadProduct.airports.authorities
        let isAirportsMissing = airports.contains(where: wantedProducts.contains)
            && !airports.allSatisfy(holdsCurrentEdition)
        let arePlatesByVolume = !listedSheetIds(in: .dtppVolumes).isEmpty
        let products = wantedProducts.filter {
            !airports.contains($0) && !(arePlatesByVolume && $0 == .faaDtpp) && !holdsCurrentEdition(of: $0)
        }
        let sheets = ChartSet.all.flatMap { currentSheets(of: $0) }.filter {
            isWanted(.sheet($0.key)) && !isSheetInstalled($0)
        }
        return (isAirportsMissing ? 1 : 0) + (isAreaTerrainMissing ? 1 : 0) + products.count + sheets.count
    }

    /// Space used by downloads, without what came with the app.
    var downloadedBytes: Int64 {
        let packs = installedPacks.filter { !$0.isBundledSeed }.reduce(Int64(0)) { $0 + $1.sizeBytes }
        let sheets = ChartSet.all
            .flatMap { currentSheets(of: $0) + upcomingSheets(of: $0) }
            .filter(isSheetInstalled)
            .reduce(Int64(0)) { $0 + $1.bytes }
        return packs + sheets + areaTerrainBytes
    }

    /// Stops one entry of the queue, or takes it out before it starts.
    func stopDownload(_ entry: AeroDownloadQueueEntry) {
        switch entry.item {
        case .product(let authority):
            stopProductDownload(authority)
        case .sheet(let key):
            guard let set = ChartSet.all.first(where: { $0.ownsKey(key) }) else { return }
            stopSheetDownload(id: set.memberId(ofKey: key), in: set)
        case .areaTerrain:
            stopAreaTerrain()
        }
    }
}
