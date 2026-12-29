import FlightDeckKit
import Foundation

/// Something offered as one download, although it can consist of several published files.
@MainActor
struct PadDownloadProduct: Identifiable {
    let title: String
    let symbol: String
    let authorities: [AeroDataAuthority]

    nonisolated var id: String { title }

    static let airports = PadDownloadProduct(
        title: "Airports, navaids and airspace", symbol: "mappin.and.ellipse",
        authorities: AeroDataPackStore.nasrBundleAuthorities
    )
    static let procedures = PadDownloadProduct(
        title: "Procedures and airways", symbol: "point.topleft.down.to.point.bottomright.curvepath",
        authorities: [.faaCifp]
    )
    static let plates = PadDownloadProduct(
        title: "Approach plates and diagrams", symbol: "doc.text.image", authorities: [.faaDtpp]
    )
    static let charts = [
        PadDownloadProduct(title: "Terminal area charts", symbol: "building.2", authorities: [.faaVfrTerminal]),
        PadDownloadProduct(title: "IFR low altitude charts", symbol: "airplane", authorities: [.faaIfrLow]),
        PadDownloadProduct(title: "IFR high altitude charts", symbol: "airplane.departure", authorities: [.faaIfrHigh]),
    ]
}

extension PadDownloadProduct {
    func phase(in store: AeroDataPackStore) -> AeroDownloadPhase? {
        if authorities.count == 1, let authority = authorities.first {
            return store.activity.phase(of: .product(authority))
        }
        return store.bundleDownloadPhase(for: authorities)
    }

    /// Whether the edition in effect is here as last corrected and will be replaced by the next one.
    func isKept(in store: AeroDataPackStore) -> Bool {
        authorities.allSatisfy(store.holdsCurrentEdition) && isWanted(in: store) && missingCorrection(in: store) == nil
    }

    private func isWanted(in store: AeroDataPackStore) -> Bool {
        authorities.allSatisfy { store.isWanted(.product($0)) }
    }

    /// Whether removing it changes something. What only an area needs goes with that area.
    func canRemove(in store: AeroDataPackStore) -> Bool {
        store.hasInstalledEdition(in: authorities) && !authorities.allSatisfy { store.isForAreasOnly(.product($0)) }
    }

    private func missingCorrection(in store: AeroDataPackStore) -> AeroPackCorrection? {
        authorities.lazy.compactMap(store.pendingCorrection).first
    }

    func status(in store: AeroDataPackStore) -> PadDownloadStatus {
        let bytes = authorities.compactMap { store.availableCycles(for: $0).first?.bytes }.reduce(0, +)
        if let running = PadDownloadStatus(phase(in: store), bytes: authorities.count == 1 ? bytes : 0) {
            return running
        }
        let editions = authorities.map { store.validity(for: $0) }
        for case .expiredInvalid(let pack, _) in editions {
            return PadDownloadStatus(
                text: "Expired on \(PadDownloadWords.day(pack.effectiveUntilUtc)). Download the current edition.",
                level: .stop
            )
        }
        for case .notYetEffective(let pack, _) in editions {
            return PadDownloadStatus(
                text: "Starts on \(PadDownloadWords.day(pack.effectiveFromUtc)). There is no current edition here.",
                level: .caution
            )
        }
        let packs = editions.compactMap(\.activePack)
        guard packs.count == authorities.count, let end = packs.map(\.effectiveUntilUtc).min() else {
            if bytes > 0 { return PadDownloadStatus(text: PadDownloadWords.size(bytes)) }
            return PadDownloadStatus(text: store.lastCatalogCheckUtc == nil ? "Size not known yet" : "Not published yet")
        }
        if let missing = missingCorrection(in: store) {
            return PadDownloadStatus(text: "A corrected edition is published. \(missing.note)", level: .caution)
        }
        let built = packs.allSatisfy(\.isBundledSeed) ? "Came with the app, valid" : "Valid"
        let notes = packs.compactMap(\.correction).map { " \($0.note)" }.joined()
        return PadDownloadStatus(
            text: "\(built) until \(PadDownloadWords.day(end)). \(outlook(in: store, editions))\(notes)"
        )
    }

    /// What happens when the edition in effect ends.
    private func outlook(in store: AeroDataPackStore, _ editions: [AeroPackValidity]) -> String {
        guard isWanted(in: store) else { return "Download it to keep it current." }
        let isNextHere = editions.allSatisfy {
            if case .valid(_, _, let hasNext) = $0 { hasNext } else { false }
        }
        if isNextHere { return "The next edition is here." }
        let isNextPublished = zip(authorities, editions).contains { authority, edition in
            guard let pack = edition.activePack else { return false }
            return store.availableCycles(for: authority).contains { $0.effectiveOn > pack.effectiveDate }
        }
        return isNextPublished ? "The next edition is published." : "Updates by itself."
    }

    /// Where the latest published edition is, for the map in the row.
    func coverage(in store: AeroDataPackStore) -> [PadCoverageItem] {
        guard let entry = authorities.compactMap({ store.availableCycles(for: $0).first }).first,
              let area = CoverageArea(id: title, bounds: entry.bounds, coverage: entry.coverage)
        else { return [] }
        let state: PadCoverageState = switch phase(in: store) {
        case .failed: .failed
        case .some: .downloading
        case nil: isKept(in: store) ? .installed : .available
        }
        return [PadCoverageItem(area: area, title: title, state: state)]
    }
}
