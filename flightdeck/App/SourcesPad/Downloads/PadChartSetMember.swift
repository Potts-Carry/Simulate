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
    let phase: AeroDownloadPhase?
    private let isCurrentHere: Bool
    private let isUpcomingHere: Bool

    init(id: String, set: ChartSet, store: AeroDataPackStore) {
        self.id = id
        self.set = set
        current = store.currentSheet(id: id, in: set)
        upcoming = store.upcomingSheet(id: id, in: set)
        isKept = store.isSubscribed(id, in: set)
        phase = store.activity.phase(of: .sheet(set.keyPrefix + id))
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
    var isRunning: Bool { phase?.isActive == true }

    /// Size of the editions that are not here.
    var missingBytes: Int64 {
        let now = isCurrentHere ? 0 : current?.bytes ?? 0
        let next = isUpcomingHere ? 0 : upcoming?.bytes ?? 0
        return (now > 0 ? now : sheet?.bytes ?? 0) + next
    }

    var area: CoverageArea? {
        sheet.flatMap { CoverageArea(id: id, bounds: $0.bounds, coverage: $0.coverage) }
    }

    func matches(_ query: String) -> Bool {
        title.localizedCaseInsensitiveContains(query)
            || states.contains { $0.caseInsensitiveCompare(query) == .orderedSame }
    }

    var status: PadDownloadStatus {
        let bytes = sheet?.bytes ?? 0
        if let running = PadDownloadStatus(phase, bytes: bytes) { return running }
        let size = PadDownloadWords.size(bytes)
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
                  let area = CoverageArea(id: id, bounds: sheet.bounds, coverage: sheet.coverage) else { return nil }
            let state: PadCoverageState = switch store.activity.phase(of: .sheet(sheet.key)) {
            case .failed: .failed
            case .some: .downloading
            case nil: store.isSubscribed(id, in: set) && store.isSheetInstalled(sheet) ? .installed : .available
            }
            return PadCoverageItem(area: area, title: sheet.title, state: state)
        }
    }
}
