import FlightDeckKit
import Foundation

/// One sheet, volume or region of a set, with the editions of it that are here.
@MainActor
struct PadChartSetMember: Identifiable {
    let id: String
    let set: ChartSet
    let current: ChartSheets.Sheet?
    let upcoming: ChartSheets.Sheet?
    let isKept: Bool
    /// The pilot chose it by itself, so it can be removed by itself. What an area needs goes with the area.
    let isOwn: Bool
    let isRunning: Bool
    let area: CoverageArea?
    private let isCurrentHere: Bool
    private let isUpcomingHere: Bool

    init(id: String, set: ChartSet, store: AeroDataPackStore) {
        self.id = id
        self.set = set
        current = store.currentSheet(id: id, in: set)
        upcoming = store.upcomingSheet(id: id, in: set)
        isKept = store.isWanted(.sheet(set.keyPrefix + id))
        isOwn = store.isSubscribed(id, in: set)
        isRunning = store.activity.activeItems.contains(.sheet(set.keyPrefix + id))
        area = store.area(ofSheet: id, in: set)
        isCurrentHere = current.map(store.isSheetInstalled) ?? true
        isUpcomingHere = upcoming.map(store.isSheetInstalled) ?? true
    }

    var sheet: ChartSheets.Sheet? { current ?? upcoming }
    var title: String { sheet?.title ?? id }
    private var states: [String] { sheet?.states ?? [] }

    /// The states it covers. The FAA writes XX for the islands that are not part of a state.
    var places: String {
        states.map { $0 == "XX" ? "Pacific islands" : $0 }.formatted(.list(type: .and, width: .narrow))
    }

    /// Every published edition is here and later ones will follow.
    var isComplete: Bool { isKept && isCurrentHere && isUpcomingHere }
    var item: AeroDownloadItem { .sheet(set.keyPrefix + id) }

    /// Size of the editions that are not here.
    var missingBytes: Int64 {
        let now = isCurrentHere ? 0 : current?.bytes ?? 0
        let next = isUpcomingHere ? 0 : upcoming?.bytes ?? 0
        return (now > 0 ? now : sheet?.bytes ?? 0) + next
    }

    func matches(_ query: String) -> Bool {
        title.localizedCaseInsensitiveContains(query)
            || states.contains { $0.caseInsensitiveCompare(query) == .orderedSame }
    }

    /// `phase` is asked for by the row that shows it. Every step of a download changes it.
    func status(_ phase: AeroDownloadPhase?) -> PadDownloadStatus {
        let bytes = sheet?.bytes ?? 0
        if let running = PadDownloadStatus(phase, bytes: bytes) { return running }
        let size = PadDownloadWords.size(bytes) + (isKept && !isOwn ? ", for your areas" : "")
        if isKept, !isCurrentHere {
            return PadDownloadStatus(text: "The current edition is not here, \(size)", level: .caution)
        }
        if isKept, let upcoming {
            let day = PadDownloadWords.day(upcoming.effectiveFromUtc)
            return PadDownloadStatus(
                text: "\(size), edition of \(day) \(isUpcomingHere ? "is here" : "is published")"
            )
        }
        return PadDownloadStatus(text: size)
    }
}

extension PadCoverageItem {
    /// Every listed member of a set with a published area, with what this iPad holds of it.
    @MainActor
    static func members(of set: ChartSet, in store: AeroDataPackStore) -> [PadCoverageItem] {
        store.listedSheetIds(in: set).compactMap { id in
            guard let sheet = store.currentSheet(id: id, in: set) ?? store.upcomingSheet(id: id, in: set),
                  let area = store.area(ofSheet: id, in: set) else { return nil }
            let item = AeroDownloadItem.sheet(sheet.key)
            let state: PadCoverageState = if store.activity.activeItems.contains(item) {
                .downloading
            } else if store.activity.items.contains(item) {
                .failed
            } else {
                store.isWanted(item) && store.isSheetInstalled(sheet) ? .installed : .available
            }
            return PadCoverageItem(area: area, title: sheet.title, state: state)
        }
    }
}
